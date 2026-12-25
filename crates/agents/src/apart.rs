//! To macOS a program belongs to the one that started it, and may see the screen if that one may.
//! What is named in agents.json gets a picture, not the screen: it is started as a program of its
//! own, which macOS judges by itself.

use std::io::Result;
use std::process::Command;

/// Whether a command that ended so may have been kept from the person's own network. macOS does that
/// to a program that is on its own and no app, and as a rule asks nobody. A machine that is switched
/// off sounds the same.
pub fn may_be_kept_in(last_words: &str) -> bool {
    let no_way = ["No route to host", "EHOSTUNREACH"];
    cfg!(target_os = "macos") && no_way.iter().any(|said| last_words.contains(said))
}

/// A command that is on its own from the start.
#[cfg(not(target_os = "macos"))]
pub fn command(program: &str, arguments: &[String]) -> Result<Command> {
    let mut command = Command::new(program);
    command.args(arguments);
    Ok(command)
}

#[cfg(target_os = "macos")]
pub use mac::command;

#[cfg(target_os = "macos")]
mod mac {
    use super::{Command, Result};
    use std::ffi::{CStr, CString, c_char, c_int, c_short, c_void};
    use std::io::{Error, ErrorKind};
    use std::os::unix::process::CommandExt;
    use std::ptr::{null, null_mut};

    /// It is in no header of macOS. LLDB, Chromium and Qt Creator call it for the same reason.
    const DISCLAIM: &CStr = c"responsibility_spawnattrs_setdisclaim";
    type Disclaim = unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int;

    /// A command that macOS holds answerable for itself, with whatever it starts. Where macOS
    /// cannot be told so there is none, for it could see the screen.
    pub fn command(program: &str, arguments: &[String]) -> Result<Command> {
        let start = Start::of(program, arguments)?;
        let mut command = Command::new(program);
        // SAFETY: between fork and exec it only makes the one call, with what was made ready here.
        unsafe { command.pre_exec(move || Err(start.go())) };
        Ok(command)
    }

    /// All that the start needs: after a fork nothing may be made any more.
    struct Start {
        how: libc::posix_spawnattr_t,
        program: CString,
        /// They point into `_words`, and a null is the last.
        arguments: Vec<*mut c_char>,
        _words: Vec<CString>,
    }

    // SAFETY: once it is made nobody changes it, and its pointers lead to memory that it owns.
    unsafe impl Send for Start {}
    // SAFETY: as above.
    unsafe impl Sync for Start {}

    impl Start {
        fn of(program: &str, arguments: &[String]) -> Result<Start> {
            // SAFETY: it looks a name up in what is loaded already.
            let disclaim = unsafe { libc::dlsym(libc::RTLD_DEFAULT, DISCLAIM.as_ptr()) };
            if disclaim.is_null() {
                let why = "this macOS would let it see your screen, so it was not started";
                return Err(Error::new(ErrorKind::Unsupported, why));
            }
            // SAFETY: under this name there has only ever been this function.
            let disclaim = unsafe { std::mem::transmute::<*mut c_void, Disclaim>(disclaim) };
            let program = CString::new(program)?;
            let mut words = vec![program.clone()];
            for word in arguments {
                words.push(CString::new(word.as_str())?);
            }
            let pointers = words.iter().map(|word| word.as_ptr().cast_mut());
            let arguments = pointers.chain([null_mut()]).collect();
            let mut how = null_mut();
            // SAFETY: it fills `how`, which `Start` gives back.
            done(unsafe { libc::posix_spawnattr_init(&mut how) })?;
            let mut start = Start { how, program, arguments, _words: words };
            // In the place of the process that calls, as exec does, and not as a child of it.
            let instead = libc::POSIX_SPAWN_SETEXEC as c_short;
            // SAFETY: `how` was made just now.
            done(unsafe { libc::posix_spawnattr_setflags(&mut start.how, instead) })?;
            // SAFETY: as above.
            done(unsafe { disclaim(&mut start.how, 1) })?;
            Ok(start)
        }

        /// Becomes the program. It only comes back with the reason why not.
        fn go(&self) -> Error {
            // SAFETY: every pointer leads into `self`, or to the environment as it is.
            Error::from_raw_os_error(unsafe {
                let environment = *libc::_NSGetEnviron();
                let (program, arguments) = (self.program.as_ptr(), self.arguments.as_ptr());
                libc::posix_spawnp(null_mut(), program, null(), &self.how, arguments, environment)
            })
        }
    }

    impl Drop for Start {
        fn drop(&mut self) {
            // SAFETY: it was made in `of`, and this happens once.
            unsafe { libc::posix_spawnattr_destroy(&mut self.how) };
        }
    }

    fn done(wrong: c_int) -> Result<()> {
        if wrong == 0 { Ok(()) } else { Err(Error::from_raw_os_error(wrong)) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        unsafe extern "C" {
            fn responsibility_get_pid_responsible_for_pid(process: libc::pid_t) -> libc::pid_t;
        }

        #[test]
        #[ignore = "the test below starts it"]
        fn who_answers_for_this() {
            let me = std::process::id() as libc::pid_t;
            // SAFETY: it only says what macOS knows of this process.
            let answers = unsafe { responsibility_get_pid_responsible_for_pid(me) };
            println!("it answers for itself: {}", answers == me);
        }

        #[test]
        fn a_command_answers_for_itself() {
            let me = std::env::current_exe().unwrap().into_os_string().into_string().unwrap();
            let this = "apart::mac::tests::who_answers_for_this";
            let words = ["--ignored", "--exact", this, "--nocapture"].map(String::from);
            let says = |mut command: Command, what: &str| {
                let said = command.output().unwrap();
                String::from_utf8_lossy(&said.stdout).contains(what)
            };
            let mut plain = Command::new(&me);
            plain.args(&words);
            assert!(says(plain, "it answers for itself: false"), "else there is nothing to see");
            assert!(says(command(&me, &words).unwrap(), "it answers for itself: true"));
        }

        #[test]
        fn a_program_that_is_not_there_says_so() {
            let missing = command("/no/such/program", &[]).unwrap().spawn().unwrap_err();
            assert_eq!(missing.kind(), ErrorKind::NotFound);
            let ended = command("/bin/sh", &["-c".into(), "exit 7".into()]).unwrap().status();
            assert_eq!(ended.unwrap().code(), Some(7));
        }
    }
}
