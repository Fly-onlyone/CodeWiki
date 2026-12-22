//! Starting the backend on this machine, telling a busy one from a gone
//! one, and stopping one that hung or was replaced.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

use super::*;
use crate::tests::{dead_address, guarded_backend, stoppable_backend, temp_dir};

/// A program that runs for about `seconds` and does nothing else: the
/// stand-in for a backend's process.
#[cfg(windows)]
fn stand_in(seconds: u32) -> Child {
    Command::new("ping")
        .args(["-n", &(seconds + 1).to_string(), "127.0.0.1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// The starts of a process whose last backend is `child`, not yet named
/// in `backend.json`.
#[cfg(windows)]
fn started_last(child: Child) -> Mutex<Starts> {
    Mutex::new(Starts {
        children: vec![Started::new(child)],
        ..Starts::default()
    })
}

/// `backend.json` in `dir`, naming `url` and, when given, the process
/// that listens there.
#[cfg(windows)]
fn publish(dir: &Path, url: &str, pid: Option<u32>) {
    let file = serde_json::json!({ "url": url, "token": "t", "pid": pid });
    std::fs::write(dir.join(BACKEND_FILE), file.to_string()).unwrap();
}

#[cfg(windows)]
fn end(starts: Mutex<Starts>) {
    let starts = starts.into_inner().unwrap_or_else(PoisonError::into_inner);
    for mut started in starts.children {
        let _ = started.child.kill();
        let _ = started.child.wait();
    }
}

#[cfg(windows)]
#[test]
fn a_start_waits_for_the_backend_this_program_is_starting() {
    let dir = temp_dir("starting");
    let child = stand_in(30);
    let pid = child.id();
    let starts = started_last(child);
    // It writes its file a moment later, once it listens.
    let url = guarded_backend("t");
    let writer = {
        let (dir, url) = (dir.clone(), url.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            publish(&dir, &url, Some(pid));
        })
    };
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    writer.join().unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 0);
    // It listened: from now on, a silence of it means it is ending.
    assert!(lock(&starts).children.last().unwrap().published.is_some());
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_still_starting_holds_up_a_start_however_long_it_takes() {
    let dir = temp_dir("slow");
    // A cold disk or a virus scan keeps it from listening past the first
    // wait, and the user presses "Try again": no second one. The guard
    // keeps no age, so how long it has run does not matter.
    let starts = started_last(stand_in(30));
    let mut spawns = 0;
    for _ in 0..2 {
        let spawn = || {
            spawns += 1;
            Err("a second backend was started".to_string())
        };
        let error = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(1)).unwrap_err();
        assert!(error.contains("did not start within"), "{error}");
    }
    assert_eq!(spawns, 0);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_that_ends_unanswered_while_waited_for_is_replaced_once() {
    let dir = temp_dir("ending");
    let starts = started_last(stand_in(30));
    // A stale file of another backend, which does not answer.
    publish(&dir, &dead_address(), None);
    let url = guarded_backend("t");
    let ended = AtomicBool::new(false);
    let mut spawns = 0;
    std::thread::scope(|scope| {
        // It ends without answering while the start waits for it.
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            let mut starts = lock(&starts);
            let last = starts.children.last_mut().unwrap();
            last.child.kill().unwrap();
            last.child.wait().unwrap();
            ended.store(true, Ordering::SeqCst);
        });
        let spawn = || {
            spawns += 1;
            // Only once the one waited for ended: the start did wait.
            assert!(ended.load(Ordering::SeqCst));
            assert!(!dir.join(BACKEND_FILE).exists(), "the stale file stayed");
            publish(&dir, &url, None);
            Ok(stand_in(30))
        };
        let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
        assert_eq!(backend.url(), url);
    });
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn two_starts_waiting_for_a_backend_that_ends_replace_it_once() {
    let dir = temp_dir("two");
    let starts = started_last(stand_in(30));
    let url = guarded_backend("t");
    let spawns = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let start = || {
            let spawn = || {
                spawns.fetch_add(1, Ordering::SeqCst);
                // A slow start, as of a program being scanned.
                std::thread::sleep(Duration::from_millis(300));
                publish(&dir, &url, None);
                Ok(stand_in(30))
            };
            Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10))
        };
        let first = scope.spawn(start);
        let second = scope.spawn(start);
        std::thread::sleep(Duration::from_millis(500));
        {
            let mut starts = lock(&starts);
            let last = starts.children.last_mut().unwrap();
            last.child.kill().unwrap();
            last.child.wait().unwrap();
        }
        assert_eq!(first.join().unwrap().unwrap().url(), url);
        assert_eq!(second.join().unwrap().unwrap().url(), url);
    });
    assert_eq!(spawns.load(Ordering::SeqCst), 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_that_listened_and_is_silent_now_is_waited_for_until_it_ends() {
    let dir = temp_dir("published");
    // It listened and published, and now drains after a shutdown: its
    // file is still there, its port no longer answers, its process runs.
    let child = stand_in(30);
    publish(&dir, &dead_address(), Some(child.id()));
    let starts = started_last(child);
    let url = guarded_backend("t");
    let ended = AtomicBool::new(false);
    let mut spawns = 0;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            let mut starts = lock(&starts);
            let last = starts.children.last_mut().unwrap();
            last.child.kill().unwrap();
            last.child.wait().unwrap();
            ended.store(true, Ordering::SeqCst);
        });
        let spawn = || {
            spawns += 1;
            // Never beside it: only once it ended.
            assert!(
                ended.load(Ordering::SeqCst),
                "started beside a live backend"
            );
            publish(&dir, &url, None);
            Ok(stand_in(30))
        };
        let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
        assert_eq!(backend.url(), url);
    });
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_backend_is_started_while_starts_are_held() {
    let dir = temp_dir("held");
    let starts = Mutex::new(Starts {
        held: true,
        ..Starts::default()
    });
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("started".to_string())
    };
    let error = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(2)).unwrap_err();
    assert!(error.contains("being updated"), "{error}");
    assert_eq!(spawns, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A backend whose port is open and that answers nothing, as a starved one
/// does. It keeps every connection, and notes the lines of each request it
/// was sent.
fn silent_backend() -> (String, Arc<Mutex<Vec<String>>>) {
    use std::io::{BufRead, BufReader};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let noted = heard.clone();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let mut reader = BufReader::new(stream);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim_end().is_empty() {
                    break;
                }
                lock_list(&noted).push(line.trim_end().to_string());
            }
            kept.push(reader);
        }
    });
    (url, heard)
}

fn lock_list(list: &Mutex<Vec<String>>) -> MutexGuard<'_, Vec<String>> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A process that has ended with `code`.
#[cfg(windows)]
fn ended_with(code: u8) -> Child {
    let mut child = Command::new("cmd")
        .args(["/c", &format!("exit {code}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child.wait().unwrap();
    child
}

/// Whether `heard` holds a request to stop that carried token `t`.
fn asked_to_stop(heard: &Mutex<Vec<String>>) -> bool {
    let heard = lock_list(heard);
    heard
        .iter()
        .any(|line| line.starts_with("POST /v1/shutdown "))
        && heard
            .iter()
            .any(|line| line.eq_ignore_ascii_case("authorization: Bearer t"))
}

#[cfg(windows)]
#[test]
fn a_slow_but_live_backend_starts_no_other() {
    let dir = temp_dir("busy");
    // Its process runs and its port takes the request, but no answer comes
    // within the health check's time: a machine under load.
    let (url, _) = silent_backend();
    let child = stand_in(30);
    publish(&dir, &url, Some(child.id()));
    let starts = started_last(child);
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let backend = Backend::connect_local(&dir, &starts, spawn, Duration::from_secs(5)).unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 0);
    // Its file stays: it is the backend of this folder.
    assert!(dir.join(BACKEND_FILE).exists());
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_silent_backend_is_busy_while_its_lock_is_held_and_gone_after() {
    let dir = temp_dir("busy-lock");
    let (url, _) = silent_backend();
    // Another program started it: only its lock says that it runs.
    let held = cl_core::backend_lock::acquire(&dir).unwrap();
    publish(&dir, &url, None);
    let starts = Mutex::new(Starts::default());
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let backend = Backend::connect_local(&dir, &starts, spawn, Duration::from_secs(5)).unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 0);
    assert_eq!(backend.presence(), Presence::Busy);
    let unanswered = backend.poll_status().unwrap_err();
    assert!(unanswered.busy, "{unanswered:?}");

    // Its process ended (the lock went with it), though something still
    // holds the port open: gone.
    drop(held);
    assert_eq!(backend.presence(), Presence::Gone);
    assert!(!backend.poll_status().unwrap_err().busy);
    // Nothing listens: gone, whatever holds the lock.
    let _held = cl_core::backend_lock::acquire(&dir).unwrap();
    let dead = Backend::new(dead_address(), "t".into(), Origin::Local);
    assert_eq!(dead.presence(), Presence::Gone);
    assert!(!dead.poll_status().unwrap_err().busy);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_silent_backend_whose_process_ended_is_replaced() {
    let dir = temp_dir("ended");
    let (silent, _) = silent_backend();
    let gone = ended_with(1);
    publish(&dir, &silent, Some(gone.id()));
    let starts = started_last(gone);
    let url = guarded_backend("t");
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        publish(&dir, &url, None);
        Ok(stand_in(30))
    };
    let backend = Backend::connect_local(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_held_lock_means_adopting_not_starting() {
    let dir = temp_dir("adopt");
    // Another program's backend holds the lock and has not listened yet.
    let _held = cl_core::backend_lock::acquire(&dir).unwrap();
    let url = guarded_backend("t");
    let writer = {
        let (dir, url) = (dir.clone(), url.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            publish(&dir, &url, None);
        })
    };
    let starts = Mutex::new(Starts::default());
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    writer.join().unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_that_finds_the_lock_held_hands_over_to_the_holder() {
    let dir = temp_dir("handover");
    let url = guarded_backend("t");
    let holder = Mutex::new(None);
    let starts = Mutex::new(Starts::default());
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        // Another client's backend took the lock first: the one started
        // here exits at once with the status that says so, and the holder
        // listens a moment later.
        *holder.lock().unwrap() = Some(cl_core::backend_lock::acquire(&dir).unwrap());
        let (dir, url) = (dir.clone(), url.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            publish(&dir, &url, None);
        });
        Ok(ended_with(cl_core::backend_lock::HELD_EXIT))
    };
    let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_replacement_stops_the_hung_backend_first() {
    let dir = temp_dir("replace");
    let (silent, heard) = silent_backend();
    let child = stand_in(30);
    let pid = child.id();
    publish(&dir, &silent, Some(pid));
    let starts = started_last(child);
    let hung = Backend::published_in(&dir).unwrap();
    let url = guarded_backend("t");
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        // Asked with its token, then ended after the stop timeout.
        assert!(asked_to_stop(&heard), "{:?}", lock_list(&heard));
        assert_eq!(lock(&starts).child_alive(pid), Some(false));
        publish(&dir, &url, None);
        Ok(stand_in(30))
    };
    let backend = hung
        .replace_in(
            &dir,
            &starts,
            spawn,
            &|_| panic!("a backend this program started is ended by its Child"),
            Duration::from_millis(500),
            Duration::from_secs(10),
        )
        .unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hung_backend_this_program_did_not_start_is_not_replaced() {
    let dir = temp_dir("not-ours");
    let (silent, heard) = silent_backend();
    let _held = cl_core::backend_lock::acquire(&dir).unwrap();
    publish(&dir, &silent, None);
    let hung = Backend::published_in(&dir).unwrap();
    let starts = Mutex::new(Starts::default());
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let error = hung
        .replace_in(
            &dir,
            &starts,
            spawn,
            &|_| panic!("no process is certain to be the backend"),
            Duration::from_millis(300),
            Duration::from_secs(5),
        )
        .unwrap_err();
    assert!(error.contains("could not be stopped"), "{error}");
    assert!(asked_to_stop(&heard));
    assert_eq!(spawns, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn quit_stops_every_backend_this_program_started() {
    let url = stoppable_backend("secret");
    let mut listened = Started::new(stand_in(30));
    listened.published = Some((url.clone(), "secret".into()));
    let starting = Started::new(stand_in(30));
    let starts = Mutex::new(Starts {
        children: vec![listened, starting],
        ..Starts::default()
    });
    // Who is asked and who is ended, not the time: see `ROOMY_BUDGET`.
    stop_started_in(&starts, ROOMY_BUDGET);
    // The one that listened was asked with its token, and stopped.
    assert!(!Backend::new(url, "secret".into(), Origin::Local).answers());
    // Once it agreed, it finishes by itself: its process is not ended.
    assert!(lock(&starts).children[0].runs());
    // The one that never listened served nobody, and was ended.
    assert!(ends_soon(&starts, 1));
    end(starts);
}

/// The budget the app gives the stop as it quits.
#[cfg(windows)]
const QUIT_BUDGET: Duration = Duration::from_millis(150);

/// How late a quit may end in these tests. GPUI gives the quit 200 ms, but a
/// loaded test machine schedules late (519 ms in all in a workspace run on
/// 2026-12-22); what the tests guard against is a quit that waits for the
/// backend's whole answer, `ASK_TIMEOUT` (2 s).
#[cfg(windows)]
const QUIT_LATE: Duration = Duration::from_millis(1350);

/// A budget no test machine misses, for the tests of who is asked and who
/// is ended rather than of the time it takes. Under load a request to a
/// loopback port can take longer than the quit's 150 ms, and is then
/// dropped: three tests that checked both at once failed so in a workspace
/// run on 2026-12-20 and passed alone.
#[cfg(windows)]
const ROOMY_BUDGET: Duration = Duration::from_secs(1);

/// Whether `heard` holds the stop request, with its token, within two
/// seconds.
#[cfg(windows)]
fn asked_soon(heard: &Mutex<Vec<String>>) -> bool {
    let asked = Instant::now();
    while !asked_to_stop(heard) && asked.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
    }
    asked_to_stop(heard)
}

/// Whether the backend at `index` of `starts` ends long before the stand-in
/// would by itself (30 s): a process ended without a wait for it takes a
/// moment to be gone, over two seconds on a loaded machine (three tests at
/// once in a workspace run on 2026-12-22).
#[cfg(windows)]
fn ends_soon(starts: &Mutex<Starts>, index: usize) -> bool {
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(15) {
        if !lock(starts).children[index].runs() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A suspended backend takes the connection and never answers: the quit
/// must not wait for it past GPUI's 200 ms, and must not leave it running.
#[cfg(windows)]
#[test]
fn quit_ends_a_started_backend_that_never_answers_within_the_budget() {
    let (url, _heard) = silent_backend();
    let mut held = Started::new(stand_in(30));
    held.published = Some((url, "t".into()));
    let starts = Mutex::new(Starts {
        children: vec![held],
        ..Starts::default()
    });
    let quit = Instant::now();
    stop_started_in(&starts, QUIT_BUDGET);
    assert!(
        quit.elapsed() < QUIT_BUDGET + QUIT_LATE,
        "took {:?}",
        quit.elapsed()
    );
    assert!(ends_soon(&starts, 0), "the held backend still runs");
    end(starts);
}

/// A started backend that never answers is asked first, with its token, and
/// then ended.
#[cfg(windows)]
#[test]
fn quit_asks_a_started_backend_with_its_token_before_it_ends_it() {
    let (url, heard) = silent_backend();
    let mut held = Started::new(stand_in(30));
    held.published = Some((url, "t".into()));
    let starts = Mutex::new(Starts {
        children: vec![held],
        ..Starts::default()
    });
    stop_started_in(&starts, ROOMY_BUDGET);
    assert!(asked_soon(&heard));
    assert!(ends_soon(&starts, 0), "the held backend still runs");
    end(starts);
}

/// A backend another program started is only asked as the app quits, and
/// within the budget even when it does not answer.
#[cfg(windows)]
#[test]
fn quit_only_asks_a_backend_in_use_that_another_program_started() {
    let (url, heard) = silent_backend();
    let foreign = Backend::new(url, "t".into(), Origin::Local);
    let starts = Mutex::new(Starts::default());
    let quit = Instant::now();
    stop_on_quit_in(&starts, Some(&foreign), QUIT_BUDGET);
    assert!(
        quit.elapsed() < QUIT_BUDGET + QUIT_LATE,
        "took {:?}",
        quit.elapsed()
    );
    // The ask has at most `QUIT_ASK_TIMEOUT` whatever the budget, which a
    // loaded machine can miss (see `ROOMY_BUDGET`): one of three quits, each
    // to a backend of its own, must reach it.
    let asked = asked_soon(&heard)
        || (0..2).any(|_| {
            let (url, heard) = silent_backend();
            let foreign = Backend::new(url, "t".into(), Origin::Local);
            stop_on_quit_in(&starts, Some(&foreign), QUIT_BUDGET);
            asked_soon(&heard)
        });
    assert!(asked);
}

#[test]
fn a_backend_never_inherits_the_mark_of_a_program_under_an_old_name() {
    let command = serve_command(Path::new("codelore"), Path::new("data"));
    let removed = command
        .get_envs()
        .find(|(name, _)| *name == std::ffi::OsStr::new(cl_core::env::LEGACY_ENV));
    assert_eq!(
        removed,
        Some((std::ffi::OsStr::new(cl_core::env::LEGACY_ENV), None))
    );
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["serve"]);
}

#[cfg(windows)]
#[test]
fn a_refused_backend_whose_process_holds_the_lock_is_busy_not_gone() {
    let dir = temp_dir("refused-held");
    // Started by another program, not listening (yet, or any more), and
    // its process alive: only the lock says so.
    let held = cl_core::backend_lock::acquire(&dir).unwrap();
    publish(&dir, &dead_address(), None);
    let backend = Backend::published_in(&dir).unwrap();
    assert_eq!(backend.presence(), Presence::Busy);
    // Its process ended: gone.
    drop(held);
    assert_eq!(backend.presence(), Presence::Gone);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_hung_backend_left_by_an_ended_program_is_ended_by_its_certain_process() {
    let dir = temp_dir("left-behind");
    let (silent, _) = silent_backend();
    // A bridge that has ended started it: no running program has its
    // `Child`. It holds the lock and named itself.
    let child = Mutex::new(stand_in(30));
    let pid = child.lock().unwrap().id();
    let lock = Mutex::new(Some(cl_core::backend_lock::acquire(&dir).unwrap()));
    let pid_file = dir.join(cl_core::backend_lock::PID_FILE);
    publish(&dir, &silent, Some(pid));
    let hung = Backend::published_in(&dir).unwrap();
    let starts = Mutex::new(Starts::default());
    let ended = Mutex::new(Vec::new());
    let end_hung = |pid: u32| {
        ended.lock().unwrap().push(pid);
        let mut child = child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        // The lock went with its process.
        *lock.lock().unwrap() = None;
        true
    };
    let url = guarded_backend("t");
    let mut spawns = 0;
    let mut spawn = || {
        spawns += 1;
        publish(&dir, &url, None);
        Ok(stand_in(30))
    };
    // The lock names another process (this one wrote it): not certain, so
    // nothing is ended and the replace is refused.
    let error = hung
        .replace_in(
            &dir,
            &starts,
            &mut spawn,
            &end_hung,
            Duration::from_millis(300),
            Duration::from_secs(5),
        )
        .unwrap_err();
    assert!(error.contains("could not be stopped"), "{error}");
    assert!(ended.lock().unwrap().is_empty());
    // The holder named itself, as `codelore serve` does: ended.
    std::fs::write(&pid_file, pid.to_string()).unwrap();
    assert_eq!(hung.certain_pid(), Some(pid));
    let backend = hung
        .replace_in(
            &dir,
            &starts,
            &mut spawn,
            &end_hung,
            Duration::from_millis(300),
            Duration::from_secs(10),
        )
        .unwrap();
    assert_eq!(*ended.lock().unwrap(), [pid]);
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}
