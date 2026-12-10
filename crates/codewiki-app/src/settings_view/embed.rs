//! The embedder's part of the settings: its job, its models and its test.

use super::*;

impl AppView {
    /// Ask the backend for the embedding job (`GET /v1/embed/job`), and go on
    /// asking while it runs. A backend on another machine refuses to say, and
    /// is not asked.
    pub(crate) fn load_embed_job(&mut self, cx: &mut Context<Self>) {
        if self.backend.as_ref().is_none_or(Backend::is_remote) {
            self.settings.embed_job = None;
            return;
        }
        self.settings_request(
            cx,
            |backend| backend.get("/v1/embed/job"),
            |this, result, cx| match result {
                Ok(body) => this.take_embed_job(job_in(&body), cx),
                Err(error) => log::warn!("could not read the embedding job: {error}"),
            },
        );
    }

    /// Ask the backend which models the chosen embedding server has
    /// (`GET /v1/settings/embed/models`). A backend on another machine is not
    /// asked, as for the job.
    pub(crate) fn load_embed_models(&mut self, cx: &mut Context<Self>) {
        // The retry of the server before is over, and so is its answer.
        let seq = self.settings.embed_seq.bump();
        self.settings.embed_backoff.reset();
        if self.backend.as_ref().is_none_or(Backend::is_remote) {
            self.settings.embed_models = None;
            return;
        }
        // The list of the server before is not the list of this one.
        self.settings.embed_models = None;
        self.settings_request(
            cx,
            |backend| backend.get("/v1/settings/embed/models"),
            move |this, result, cx| {
                if !this.settings.embed_seq.is_current(seq) {
                    return;
                }
                match result {
                    Ok(body) => {
                        this.settings.embed_models = Some(body);
                        this.page_filled = Some(crate::ready::Fill::Models);
                        this.retry_embed_models(seq, cx);
                    }
                    Err(error) => {
                        this.settings.embed_models = None;
                        log::warn!("could not read the embedding models: {error}");
                    }
                }
            },
        );
    }

    /// Ask the server for its models again and keep the list shown until the
    /// answer comes, so the page does not flicker. The answer may say that a
    /// server which was not reachable is: that is said in a toast. Used by
    /// the retry and by "Refresh".
    pub(super) fn probe_embed_models(&mut self, seq: u64, cx: &mut Context<Self>) {
        if self.backend.as_ref().is_none_or(Backend::is_remote) {
            return;
        }
        self.settings_request(
            cx,
            |backend| backend.get("/v1/settings/embed/models"),
            move |this, result, cx| {
                if !this.settings.embed_seq.is_current(seq) {
                    return;
                }
                match result {
                    Ok(body) => {
                        let provider = body["provider"].as_str().unwrap_or("").to_string();
                        let reachable = body["reachable"] == true;
                        let before = this.settings.embed_models.as_ref().map(|models| {
                            (
                                models["provider"].as_str().unwrap_or(""),
                                models["reachable"] != false,
                            )
                        });
                        let first = before.is_none();
                        let came_up = embed_came_up(before, (&provider, reachable));
                        this.settings.embed_models = Some(body);
                        if first {
                            this.page_filled = Some(crate::ready::Fill::Models);
                        }
                        if came_up {
                            this.notify_user(
                                crate::toasts::Notice {
                                    key: "embed-server".into(),
                                    tone: Tone::Success,
                                    topic: crate::toasts::Topic::EmbedServer,
                                    title: format!(
                                        "Connected to {}",
                                        settings_pages::server_label(&provider)
                                    ),
                                    body: None,
                                    action: None,
                                    throttle: false,
                                },
                                cx,
                            );
                        }
                        this.retry_embed_models(seq, cx);
                    }
                    Err(error) => log::warn!("could not read the embedding models: {error}"),
                }
            },
        );
    }

    /// "Refresh", or the window shown again: ask at once and start the waits
    /// from the first.
    pub(crate) fn refresh_embed_models(&mut self, cx: &mut Context<Self>) {
        self.settings.embed_backoff.reset();
        let seq = self.settings.embed_seq.bump();
        self.probe_embed_models(seq, cx);
    }

    /// The window has come back to the screen: a server that was not
    /// reachable is asked once, and the retry goes on from the first wait.
    pub(crate) fn resume_embed_retry(&mut self, cx: &mut Context<Self>) {
        if self.embed_step() == EmbedStep::Stop {
            return;
        }
        self.refresh_embed_models(cx);
    }

    /// Drop the retry of the embedding server, and any answer on its way.
    pub(crate) fn stop_embed_retry(&mut self) {
        self.settings.embed_seq.bump();
    }

    pub(super) fn embed_step(&self) -> EmbedStep {
        embed_step(
            matches!(self.page, Page::Settings(Category::Search)),
            self.backend.as_ref().is_none_or(Backend::is_remote),
            self.window_on_screen(),
            self.settings
                .embed_models
                .as_ref()
                .and_then(|models| models["reachable"].as_bool()),
        )
    }

    /// Ask again after the next wait while the server is not reachable.
    /// `seq` numbers the questions this belongs to.
    pub(super) fn retry_embed_models(&mut self, seq: u64, cx: &mut Context<Self>) {
        if self.embed_step() == EmbedStep::Stop {
            return;
        }
        let delay = self.settings.embed_backoff.next_delay();
        self.wait_to_probe_embed(seq, delay, cx);
    }

    pub(super) fn wait_to_probe_embed(
        &mut self,
        seq: u64,
        delay: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            _ = this.update(cx, |this, cx| {
                if !this.settings.embed_seq.is_current(seq) {
                    return;
                }
                match this.embed_step() {
                    EmbedStep::Stop => {}
                    // Minimized: ask nothing, and look again soon.
                    EmbedStep::Wait => this.wait_to_probe_embed(seq, EMBED_IDLE, cx),
                    EmbedStep::Probe => this.probe_embed_models(seq, cx),
                }
            });
        })
        .detach();
    }

    /// Keep what the backend says about the job.
    pub(super) fn take_embed_job(&mut self, job: Option<Value>, cx: &mut Context<Self>) {
        let ended = job_ended(self.settings.embed_job.as_ref(), job.as_ref());
        let runs = job.as_ref().is_some_and(settings_pages::job_runs);
        self.settings.embed_job = job;
        if runs {
            self.watch_embed_job(cx);
        }
        // A job that ended may have changed what the settings say.
        if ended {
            self.load_settings(cx);
        }
    }

    /// Ask for the job again in a moment. One such wait at a time.
    pub(super) fn watch_embed_job(&mut self, cx: &mut Context<Self>) {
        if self.settings.embed_job_watched {
            return;
        }
        self.settings.embed_job_watched = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(JOB_PAUSE).await;
            _ = this.update(cx, |this, cx| {
                this.settings.embed_job_watched = false;
                this.load_embed_job(cx);
            });
        })
        .detach();
    }

    /// Send the chosen embedder one small request.
    pub(super) fn test_embedder(&mut self, cx: &mut Context<Self>) {
        self.settings.embed_test = Tested::Running;
        cx.notify();
        self.settings_request(
            cx,
            |backend| backend.post("/v1/settings/test/embed", &json!({})),
            |this, result, _| this.settings.embed_test = test_line(result),
        );
    }
}
