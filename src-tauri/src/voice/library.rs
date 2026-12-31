//! transcribe.cpp, the engine that writes down what is heard, as its C header describes it.

use super::hearing::{Pace, Writer};
use crate::common::{Reason, Res};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows::{
    Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LoadLibraryExW,
    },
    core::{PCSTR, PCWSTR},
};

const AUTO: c_int = 0;
const ONLY_PROCESSOR: c_int = 1;
/// How much of what came before it looks at each time.
const LEFT: i32 = 5600;

#[repr(C)]
#[derive(Default)]
struct Loading {
    size: u64,
    backend: c_int,
    device: usize,
    no_mmap: bool,
    metadata_only: bool,
}

#[repr(C)]
#[derive(Default)]
struct Working {
    size: u64,
    threads: c_int,
    kv_type: c_int,
    context: i32,
}

#[repr(C)]
struct Asking {
    size: u64,
    task: c_int,
    timestamps: c_int,
    pnc: c_int,
    itn: c_int,
    diarize: c_int,
    language: *const c_char,
    target_language: *const c_char,
    keep_special_tags: bool,
    family: *const c_void,
    drafts: i32,
    vocabulary: *const *const c_char,
    many_words: i32,
    prompt: *const c_char,
    prefix: *const c_char,
    style: c_int,
}

#[repr(C)]
struct Streaming {
    size: u64,
    family: *const Buffered,
    commit_policy: c_int,
    agreement: u32,
}

/// What every family of models begins with. Its own go after it, aligned as it is.
#[repr(C)]
#[derive(Default)]
struct Family {
    size: u64,
    kind: u32,
}

#[repr(C)]
#[derive(Default)]
struct Buffered {
    family: Family,
    left_ms: i32,
    chunk_ms: i32,
    right_ms: i32,
}

#[repr(C)]
struct Written {
    size: u64,
    full: *const c_char,
    full_bytes: u64,
    committed: *const c_char,
    committed_bytes: u64,
    tentative: *const c_char,
    tentative_bytes: u64,
    raw_start: u64,
}

type Session = *mut c_void;

macro_rules! calls {
    ($($name:ident: $symbol:literal, fn($($arg:ty),*) $(-> $out:ty)?;)*) => {
        struct Calls { $($name: unsafe extern "C" fn($($arg),*) $(-> $out)?,)* }
        impl Calls {
            fn find(library: windows::Win32::Foundation::HMODULE) -> Res<Self> {
                Ok(Self { $($name: {
                    // SAFETY: the library is loaded, and is never let go.
                    let found = unsafe { GetProcAddress(library, PCSTR(concat!($symbol, "\0").as_ptr())) };
                    let found = found.ok_or_else(|| Reason::VoiceFailed.with($symbol))?;
                    // SAFETY: its header declares it like this, and `check` compares the sizes.
                    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn($($arg),*) $(-> $out)?>(found) }
                },)* })
            }
        }
    };
}

calls! {
    size_of: "transcribe_abi_struct_size", fn(c_int) -> usize;
    init_backends: "transcribe_init_backends", fn(*const c_char) -> c_int;
    init_loading: "transcribe_model_load_params_init", fn(*mut Loading);
    load: "transcribe_model_load_file", fn(*const c_char, *const Loading, *mut *mut c_void) -> c_int;
    init_working: "transcribe_session_params_init", fn(*mut Working);
    session: "transcribe_session_init", fn(*mut c_void, *const Working, *mut Session) -> c_int;
    init_asking: "transcribe_run_params_init", fn(*mut Asking);
    run: "transcribe_run", fn(Session, *const f32, c_int, *const Asking) -> c_int;
    whole: "transcribe_full_text", fn(Session) -> *const c_char;
    init_streaming: "transcribe_stream_params_init", fn(*mut Streaming);
    init_buffered: "transcribe_parakeet_buffered_stream_ext_init", fn(*mut Buffered);
    begin: "transcribe_stream_begin", fn(Session, *const Asking, *const Streaming) -> c_int;
    feed: "transcribe_stream_feed", fn(Session, *const f32, c_int, *mut c_void) -> c_int;
    finalize: "transcribe_stream_finalize", fn(Session, *mut c_void) -> c_int;
    init_written: "transcribe_stream_text_init", fn(*mut Written);
    written: "transcribe_stream_get_text", fn(Session, *mut Written) -> c_int;
    reset: "transcribe_stream_reset", fn(Session);
}

impl Calls {
    /// Another version could have them otherwise, and that would read what is not its own.
    fn check(&self) -> Res<()> {
        let known = [
            (0, size_of::<Loading>()),
            (1, size_of::<Working>()),
            (2, size_of::<Asking>()),
            (3, size_of::<Streaming>()),
            (10, size_of::<Written>()),
        ];
        for (id, own) in known {
            // SAFETY: it only looks a number up.
            let theirs = unsafe { (self.size_of)(id) };
            if theirs != own {
                return Err(Reason::VoiceFailed.with(format!("{id}: {theirs} and not {own}")));
            }
        }
        // This one has no number to ask for: it says its size when it is filled.
        let mut buffered = Buffered::default();
        // SAFETY: it writes there no more than the one that its header declares.
        unsafe { (self.init_buffered)(&mut buffered) };
        let is_known = buffered.family.size == size_of::<Buffered>() as u64;
        if is_known { Ok(()) } else { Err(Reason::VoiceFailed.with(buffered.family.size)) }
    }
}

/// One conversation with it. It lasts as long as the program, which has nothing else to do.
pub(super) struct Library {
    calls: Calls,
    session: Session,
}

fn told(status: c_int, what: &str) -> Res<()> {
    if status == 0 { Ok(()) } else { Err(Reason::VoiceFailed.with(format!("{what}: {status}"))) }
}

/// It takes paths in UTF-8, whatever Windows does.
fn as_c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

fn text_at(at: *const c_char) -> String {
    if at.is_null() {
        return String::new();
    }
    // SAFETY: it ends in a zero, and is copied before anything else is asked of the session.
    unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned()
}

impl Library {
    pub(super) fn open(engine: &Path, model: &Path, is_plain: bool, threads: i32) -> Res<Self> {
        let file = engine.join("transcribe.dll");
        let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        let places = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;
        // SAFETY: the name ends in a zero, and the file is the one that was checked on bringing it.
        let library = unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, places) };
        let calls = Calls::find(library.map_err(|e| Reason::VoiceFailed.with(e))?)?;
        calls.check()?;
        let mut session = null_mut();
        // SAFETY: each one is filled by its own `init` first, and what they point at outlives them.
        unsafe {
            told((calls.init_backends)(as_c(&engine.to_string_lossy()).as_ptr()), "backends")?;
            let mut loading = Loading::default();
            (calls.init_loading)(&mut loading);
            loading.backend = if is_plain { ONLY_PROCESSOR } else { AUTO };
            let mut found = null_mut();
            let path = as_c(&model.to_string_lossy());
            told((calls.load)(path.as_ptr(), &loading, &mut found), "model")?;
            let mut working = Working::default();
            (calls.init_working)(&mut working);
            working.threads = threads;
            told((calls.session)(found, &working, &mut session), "session")?;
        }
        Ok(Self { calls, session })
    }

    /// `use_it` gets what to ask for, with everything that it points at still there.
    fn asking<T>(&self, language: &str, words: &[String], use_it: impl FnOnce(&Asking) -> T) -> T {
        let language = as_c(language);
        let words: Vec<_> = words.iter().map(|w| as_c(w)).collect();
        let words: Vec<_> = words.iter().map(|w| w.as_ptr()).collect();
        // SAFETY: all of it can be zero, and `init` fills it.
        let mut asking: Asking = unsafe { std::mem::zeroed() };
        // SAFETY: it is a whole one, with the size that was checked.
        unsafe { (self.calls.init_asking)(&mut asking) };
        asking.language = language.as_ptr();
        asking.vocabulary = if words.is_empty() { null() } else { words.as_ptr() };
        asking.many_words = words.len() as i32;
        use_it(&asking)
    }
}

impl Writer for Library {
    fn begin(&mut self, language: &str, pace: Pace) -> Res<()> {
        let mut buffered = Buffered::default();
        // SAFETY: all of it can be zero, and `init` fills it.
        let mut streaming: Streaming = unsafe { std::mem::zeroed() };
        // SAFETY: both are whole, and stay here until it has begun, which copies them.
        unsafe {
            (self.calls.init_buffered)(&mut buffered);
            (self.calls.init_streaming)(&mut streaming);
        }
        (buffered.left_ms, buffered.chunk_ms, buffered.right_ms) = (LEFT, pace.step, pace.ahead);
        streaming.family = &buffered;
        // SAFETY: as above.
        let begun = self
            .asking(language, &[], |a| unsafe { (self.calls.begin)(self.session, a, &streaming) });
        told(begun, "begin")
    }

    fn feed(&mut self, samples: &[f32]) -> Res<(String, String)> {
        // SAFETY: it only reads that many, and is told nothing of how it went but its status.
        let fed = unsafe {
            (self.calls.feed)(self.session, samples.as_ptr(), samples.len() as c_int, null_mut())
        };
        told(fed, "feed")?;
        self.written()
    }

    fn end(&mut self) -> Res<String> {
        // SAFETY: a stream has begun.
        told(unsafe { (self.calls.finalize)(self.session, null_mut()) }, "end")?;
        let (sure, unsure) = self.written()?;
        self.forget();
        Ok(sure + &unsure)
    }

    fn forget(&mut self) {
        // SAFETY: with none begun it does nothing.
        unsafe { (self.calls.reset)(self.session) }
    }

    fn read(&mut self, samples: &[f32], language: &str, words: &[String]) -> Res<String> {
        let ran = self.asking(language, words, |a| {
            // SAFETY: it only reads that many, and there is no stream on.
            unsafe { (self.calls.run)(self.session, samples.as_ptr(), samples.len() as c_int, a) }
        });
        told(ran, "read")?;
        // SAFETY: the session is there.
        Ok(text_at(unsafe { (self.calls.whole)(self.session) }))
    }
}

impl Library {
    fn written(&self) -> Res<(String, String)> {
        // SAFETY: all of it can be zero, `init` fills it, and what it points at is copied here.
        unsafe {
            let mut written: Written = std::mem::zeroed();
            (self.calls.init_written)(&mut written);
            told((self.calls.written)(self.session, &mut written), "text")?;
            Ok((text_at(written.committed), text_at(written.tentative)))
        }
    }
}
