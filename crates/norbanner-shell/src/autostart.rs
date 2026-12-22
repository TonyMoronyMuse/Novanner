//! Starting Novanner when the user signs in: a logon scheduled task plus
//! a Run entry as backup, both launching the shell with `LAUNCH_ARG` so
//! the second copy exits silently instead of toggling the launcher.
//!
//! 0.8.5: the previous design deleted the Run entry once the task
//! registered and never repaired a task that a third party (Defender
//! quarantine cleanup, a startup manager) had disabled, deleted or
//! repointed, so Novanner simply did not start after a reboot. Now
//! every shell start (and Settings opening, and the installer) verifies
//! both registrations and repairs them, unless the user turned
//! autostart off in Settings: that choice is the `Autostart` marker in
//! `HKCU\Software\NovannerByTonyMorony` (1 on, 0 explicitly off,
//! absent never chosen) and is never overridden. The marker also lets
//! the watchdog know the choice instantly while Windows shuts down.

use std::env;

use windows::{
    Win32::{
        Foundation::{
            ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_TIMEOUT, HANDLE, HLOCAL, LocalFree,
            RPC_E_CHANGED_MODE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT, WIN32_ERROR,
        },
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, LookupAccountNameW, PSID,
            SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, REG_DWORD,
                REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
                RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW,
                RegSetValueExW,
            },
            TaskScheduler::{
                IExecAction, ILogonTrigger, ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE,
                TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
            },
            Threading::{
                CreateMutexW, GetCurrentProcess, OpenProcessToken, ReleaseMutex,
                WaitForSingleObject,
            },
            Variant::VARIANT,
        },
    },
    core::{BSTR, HSTRING, Interface, Owned, PCWSTR, PWSTR, w},
};

const RUN_VALUE: PCWSTR = w!("Novanner by TonyMorony");
const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NORBANNER_KEY: PCWSTR = w!(r"Software\NovannerByTonyMorony");
const MARKER_VALUE: PCWSTR = w!("Autostart");
const LAST_REPAIR_VALUE: PCWSTR = w!("AutostartUltimaReparacion");
const INSTALL_DIR_VALUE: PCWSTR = w!("InstallDir");
const STARTUP_APPROVED_RUN_KEY: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

/// Argument both autostart registrations pass: a second copy launched
/// by the other registration exits silently instead of opening the
/// launcher like a manual second launch does.
pub const LAUNCH_ARG: &str = "--inicio-automatico";

/// What Settings shows in General: the user's choice, whether each
/// registration is actually correct right now, and what was repaired.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub enabled: bool,
    pub explicit_off: bool,
    pub task_ok: bool,
    pub run_ok: bool,
    pub repaired: Vec<String>,
    pub last_repair: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
struct TaskObserved {
    enabled: bool,
    path_matches: bool,
    arguments_ok: bool,
    account_matches: bool,
    priority: i32,
    trigger_ok: bool,
    restart_ok: bool,
}

impl TaskObserved {
    fn ok(&self) -> bool {
        self.enabled
            && self.path_matches
            && self.arguments_ok
            && self.account_matches
            && self.priority == 7
            && self.trigger_ok
            && self.restart_ok
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct RunObserved {
    path_matches: bool,
    arguments_ok: bool,
    approved: bool,
}

impl RunObserved {
    fn ok(&self) -> bool {
        self.path_matches && self.arguments_ok && self.approved
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Observed {
    marker: Option<bool>,
    task: Option<TaskObserved>,
    legacy_task: bool,
    run: Option<RunObserved>,
}

struct Plan {
    intent_on: bool,
    explicit_off: bool,
    task_reasons: Vec<&'static str>,
    run_reasons: Vec<&'static str>,
    remove_legacy: bool,
    remove_residual: bool,
}

/// Pure repair decision, unit-tested: the Settings marker wins; with no
/// marker, an existing registration means the user had it on before the
/// marker existed. Explicit off never repairs anything back on.
fn plan(observed: &Observed) -> Plan {
    let explicit_off = observed.marker == Some(false);
    let intent_on = match observed.marker {
        Some(value) => value,
        None => observed.task.is_some() || observed.legacy_task || observed.run.is_some(),
    };
    let mut task_reasons = Vec::new();
    let mut run_reasons = Vec::new();
    if intent_on {
        match &observed.task {
            None => task_reasons.push("tarea de inicio ausente, recreada"),
            Some(task) => {
                if !task.enabled {
                    task_reasons.push("tarea de inicio deshabilitada, reactivada");
                }
                if !task.path_matches {
                    task_reasons.push("tarea apuntaba a otra ruta, corregida");
                }
                if !task.arguments_ok {
                    task_reasons.push("tarea sin argumento de arranque, corregida");
                }
                if !task.account_matches {
                    task_reasons.push("tarea de otra cuenta, corregida");
                }
                if task.priority != 7 {
                    task_reasons.push("prioridad de la tarea no era normal, corregida");
                }
                if !task.trigger_ok {
                    task_reasons
                        .push("disparador de inicio de sesión incorrecto o con retraso, corregido");
                }
                if !task.restart_ok {
                    task_reasons.push("reintentos de la tarea incorrectos, corregidos");
                }
            }
        }
        match &observed.run {
            None => run_reasons.push("respaldo Run ausente, restaurado"),
            Some(run) => {
                if !run.path_matches {
                    run_reasons.push("respaldo Run apuntaba a otra ruta, corregido");
                }
                if !run.arguments_ok {
                    run_reasons.push("respaldo Run sin argumento de arranque, corregido");
                }
                if !run.approved {
                    run_reasons.push("respaldo Run deshabilitado en Windows, reactivado");
                }
            }
        }
    }
    Plan {
        intent_on,
        explicit_off,
        task_reasons,
        run_reasons,
        remove_legacy: intent_on && observed.legacy_task,
        remove_residual: explicit_off
            && (observed.task.is_some() || observed.legacy_task || observed.run.is_some()),
    }
}

/// Starts `exe` at every sign-in, or stops doing so (`None`).
pub fn set(exe: Option<&str>) -> windows::core::Result<()> {
    let sid = user_sid()?;
    let _lock = ConfigurationLock::acquire(&sid)?;
    set_locked(exe, &sid)
}

fn set_locked(exe: Option<&str>, sid: &str) -> windows::core::Result<()> {
    match exe {
        Some(exe) => {
            // Both registrations, always: the task is the fast path and
            // the Run entry is the backup if the task is ever disabled
            // or deleted by a third party. The second copy launched at
            // sign-in exits silently thanks to LAUNCH_ARG.
            if let Err(error) = register_task(exe, sid) {
                crate::log::line(&format!(
                    "inicio automático: tarea no disponible, queda el respaldo Run: {error}"
                ));
            }
            set_run_value(exe)?;
            set_startup_approved()?;
            set_marker(true)?;
            delete_legacy_task(sid)?;
            clear_last_repair();
            crate::log::line(
                "inicio automático: activado (tarea de inicio de sesión + respaldo Run, prioridad normal)",
            );
        }
        None => {
            // Attempt both removals, reporting errors instead of claiming
            // the feature is off while a task can still launch the dock.
            let tasks = with_tasks(|folder| {
                delete_task(folder, &task_name(sid))?;
                delete_matching_legacy_task(folder, sid)
            });
            let registry = delete_run_value();
            let _ = delete_registry_value(STARTUP_APPROVED_RUN_KEY, RUN_VALUE);
            tasks?;
            registry?;
            set_marker(false)?;
            clear_last_repair();
            crate::log::line("inicio automático: apagado en Configuración; no se reactivará solo");
        }
    }
    Ok(())
}

/// `true` if the user wants Novanner to start at sign-in. Reads only the
/// registry, so it is instant and works while Windows shuts down. An
/// explicit off in Settings wins over any residual registration.
#[must_use]
pub fn is_enabled() -> bool {
    match marker_state() {
        Some(value) => value,
        None => run_value().is_some(),
    }
}

/// Verifies both registrations at shell start and repairs whatever a
/// third party broke, respecting an explicit off in Settings. Runs off
/// the UI thread in the deferred startup block, so the bar paints first.
pub fn migrate() {
    let exe = match env::current_exe() {
        Ok(exe) => exe.to_string_lossy().into_owned(),
        Err(error) => {
            crate::log::line(&format!(
                "inicio automático: no se pudo verificar (ruta propia desconocida): {error}"
            ));
            return;
        }
    };
    if let Err(error) = verify_and_repair(&exe) {
        crate::log::line(&format!(
            "inicio automático: verificación pendiente: {error}"
        ));
    }
}

/// Verifies the task + Run backup for `exe` and repairs them when the
/// user's choice is on. Returns the truthful status for Settings.
/// Diagnostic lines go to novanner.log; they carry no personal data
/// (no paths, no account names).
pub fn verify_and_repair(exe: &str) -> windows::core::Result<Status> {
    let sid = user_sid()?;
    let _lock = ConfigurationLock::acquire(&sid)?;
    verify_locked(exe, &sid)
}

fn verify_locked(exe: &str, sid: &str) -> windows::core::Result<Status> {
    let observed = observe(exe, sid)?;
    let plan = plan(&observed);
    let mut repaired: Vec<String> = Vec::new();
    if plan.explicit_off {
        if plan.remove_residual {
            let tasks = with_tasks(|folder| {
                delete_task(folder, &task_name(sid))?;
                delete_matching_legacy_task(folder, sid)
            });
            let registry = delete_run_value();
            let _ = delete_registry_value(STARTUP_APPROVED_RUN_KEY, RUN_VALUE);
            tasks?;
            registry?;
            repaired.push("registro residual retirado (apagado en Configuración)".to_owned());
            set_last_repair(&repaired.join("; "));
        }
        crate::log::line(
            "inicio automático: verificación, apagado en Configuración; no se reactiva solo",
        );
    } else if plan.intent_on {
        if !owns_autostart(exe, &observed) {
            // A copy run from elsewhere never takes over the installed
            // one's autostart.
            crate::log::line(
                "inicio automático: copia no instalada; no se toca el inicio automático de la instalada",
            );
            return Ok(status(&observed, &plan, repaired));
        }
        if !plan.task_reasons.is_empty() {
            match register_task(exe, sid) {
                Ok(()) => repaired.extend(plan.task_reasons.iter().map(|r| (*r).to_owned())),
                Err(error) => crate::log::line(&format!(
                    "inicio automático: no se pudo reparar la tarea: {error}"
                )),
            }
        }
        if plan.remove_legacy {
            match delete_legacy_task(sid) {
                Ok(()) => repaired.push("tarea antigua retirada".to_owned()),
                Err(error) => crate::log::line(&format!(
                    "inicio automático: no se pudo retirar la tarea antigua: {error}"
                )),
            }
        }
        if !plan.run_reasons.is_empty() {
            match set_run_value(exe).and_then(|()| set_startup_approved()) {
                Ok(()) => repaired.extend(plan.run_reasons.iter().map(|r| (*r).to_owned())),
                Err(error) => crate::log::line(&format!(
                    "inicio automático: no se pudo reparar el respaldo Run: {error}"
                )),
            }
        }
        if observed.marker != Some(true) {
            set_marker(true)?;
            repaired.push("ajuste de inicio automático registrado".to_owned());
        }
        if repaired.is_empty() {
            crate::log::line(
                "inicio automático: verificación correcta (tarea + respaldo Run, prioridad normal, sin retraso)",
            );
        } else {
            set_last_repair(&repaired.join("; "));
            crate::log::line(&format!(
                "inicio automático: reparado: {}",
                repaired.join("; ")
            ));
        }
    } else {
        crate::log::line("inicio automático: verificación, sin ajuste previo; no se activa solo");
    }
    let observed = observe(exe, sid)?;
    Ok(status(&observed, &plan, repaired))
}

fn status(observed: &Observed, plan: &Plan, repaired: Vec<String>) -> Status {
    Status {
        enabled: plan.intent_on,
        explicit_off: plan.explicit_off,
        task_ok: observed.task.is_some_and(|task| task.ok()),
        run_ok: observed.run.is_some_and(|run| run.ok()),
        repaired,
        last_repair: last_repair(),
    }
}

/// Whether `exe` is the copy that owns autostart: the installed one
/// (InstallDir from the installer, or the conventional folder), or a
/// copy the existing registrations already point at.
fn owns_autostart(exe: &str, observed: &Observed) -> bool {
    if let Some(installed) = installed_exe() {
        if installed.eq_ignore_ascii_case(exe) {
            return true;
        }
    }
    observed.task.is_some_and(|task| task.path_matches)
        || observed.run.is_some_and(|run| run.path_matches)
}

fn installed_exe() -> Option<String> {
    if let Some(dir) = registry_string(NORBANNER_KEY, INSTALL_DIR_VALUE) {
        let dir = dir.trim_end_matches('\\');
        if !dir.is_empty() {
            return Some(format!(r"{dir}\novanner.exe"));
        }
    }
    env::var_os("LOCALAPPDATA").map(|folder| {
        format!(
            r"{}\Programs\Novanner\novanner.exe",
            folder.to_string_lossy().trim_end_matches('\\')
        )
    })
}

fn observe(exe: &str, sid: &str) -> windows::core::Result<Observed> {
    let run = run_value().map(|command| {
        let (path, arguments) = parse_run_command(&command);
        RunObserved {
            path_matches: path.eq_ignore_ascii_case(exe),
            arguments_ok: arguments.trim() == LAUNCH_ARG,
            approved: run_approved(),
        }
    });
    let (task, legacy_task) = with_tasks(|folder| {
        let task = inspect_task(folder, &task_name(sid), exe, sid)?;
        let legacy = match unsafe { folder.GetTask(&legacy_task_name()) } {
            Ok(_) => true,
            Err(error) if task_missing(&error) => false,
            Err(error) => return Err(error),
        };
        Ok((task, legacy))
    })?;
    Ok(Observed {
        marker: marker_state(),
        task,
        legacy_task,
        run,
    })
}

/// Splits a Run command into executable path and arguments, quoted or not.
fn parse_run_command(command: &str) -> (String, String) {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_owned(), rest[end + 1..].trim().to_owned());
        }
    }
    match command.split_once(char::is_whitespace) {
        Some((path, arguments)) => (path.to_owned(), arguments.trim().to_owned()),
        None => (command.to_owned(), String::new()),
    }
}

/// Query the actual startup registration for Settings, instead of
/// presenting the fast shutdown marker as proof that a task still
/// exists and is enabled.
pub fn enabled_for(exe: &str) -> windows::core::Result<bool> {
    let sid = user_sid()?;
    let observed = observe(exe, &sid)?;
    let plan = plan(&observed);
    Ok(plan.intent_on
        && (observed.task.is_some_and(|task| task.ok())
            || observed.run.is_some_and(|run| run.ok())))
}

fn inspect_task(
    folder: &ITaskFolder,
    name: &BSTR,
    exe: &str,
    sid: &str,
) -> windows::core::Result<Option<TaskObserved>> {
    // SAFETY: Read-only COM queries on a live folder, off the UI thread.
    unsafe {
        let task = match folder.GetTask(name) {
            Ok(task) => task,
            Err(error) if task_missing(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        let definition = task.Definition()?;
        let action = definition.Actions()?.get_Item(1)?.cast::<IExecAction>()?;
        let mut path = BSTR::new();
        action.Path(&mut path)?;
        let mut arguments = BSTR::new();
        let _ = action.Arguments(&mut arguments);
        let mut account = BSTR::new();
        definition.Principal()?.UserId(&mut account)?;
        let settings = definition.Settings()?;
        let mut priority = 0;
        settings.Priority(&mut priority)?;
        let mut restart_count = 0;
        let mut restart_interval = BSTR::new();
        settings.RestartCount(&mut restart_count)?;
        settings.RestartInterval(&mut restart_interval)?;
        // The trigger must be this user's logon, enabled, with no delay:
        // anything else is repaired by re-registering the whole task.
        let triggers = definition.Triggers()?;
        let mut trigger_count = 0;
        triggers.Count(&mut trigger_count)?;
        let trigger_ok = trigger_count == 1 && {
            match triggers.get_Item(1).and_then(|t| t.cast::<ILogonTrigger>()) {
                Ok(trigger) => {
                    let mut enabled = windows::Win32::Foundation::VARIANT_BOOL::default();
                    let mut delay = BSTR::new();
                    let mut user = BSTR::new();
                    let _ = trigger.Delay(&mut delay);
                    let _ = trigger.UserId(&mut user);
                    trigger.Enabled(&mut enabled).is_ok()
                        && enabled.as_bool()
                        && matches!(delay.to_string().trim(), "" | "PT0S")
                        && account_sid(&user.to_string()).is_ok_and(|owner| owner == sid)
                }
                Err(_) => false,
            }
        };
        Ok(Some(TaskObserved {
            enabled: task.Enabled()?.as_bool(),
            path_matches: path.to_string().eq_ignore_ascii_case(exe),
            arguments_ok: arguments.to_string().trim() == LAUNCH_ARG,
            account_matches: account_sid(&account.to_string()).is_ok_and(|owner| owner == sid),
            priority,
            trigger_ok,
            restart_ok: restart_count == 3 && restart_interval == "PT1M",
        }))
    }
}

/// Stable account identity survives account renames and local/domain name
/// collisions. The token buffer is pointer-aligned for TOKEN_USER.
pub(crate) fn user_sid() -> windows::core::Result<String> {
    // SAFETY: The process pseudo-handle is valid. Owned closes the real token.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Owned::new(token);
        let mut needed = 0u32;
        let _ = GetTokenInformation(*token, TokenUser, None, 0, &mut needed);
        let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
        GetTokenInformation(
            *token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        sid_string(user.User.Sid)
    }
}

fn sid_string(sid: PSID) -> windows::core::Result<String> {
    // SAFETY: Callers supply a SID in a buffer that remains alive. Windows
    // allocates the string, which LocalFree releases after conversion.
    unsafe {
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut text)?;
        let result = text.to_string();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        result.map_err(Into::into)
    }
}

fn account_sid(account: &str) -> windows::core::Result<String> {
    if account.starts_with("S-1-") {
        return Ok(account.to_owned());
    }
    let account = HSTRING::from(account);
    let (mut sid_bytes, mut domain_chars) = (0, 0);
    let mut kind = SID_NAME_USE::default();
    // SAFETY: First query sizes, then provide pointer-aligned SID storage
    // and a UTF-16 domain buffer. Both stay alive until conversion finishes.
    unsafe {
        let _ = LookupAccountNameW(
            None,
            &account,
            None,
            &mut sid_bytes,
            None,
            &mut domain_chars,
            &mut kind,
        );
        let mut sid = vec![0usize; (sid_bytes as usize).div_ceil(size_of::<usize>())];
        let mut domain = vec![0u16; domain_chars as usize];
        LookupAccountNameW(
            None,
            &account,
            Some(PSID(sid.as_mut_ptr().cast())),
            &mut sid_bytes,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_chars,
            &mut kind,
        )?;
        sid_string(PSID(sid.as_mut_ptr().cast()))
    }
}

struct ConfigurationLock(Owned<HANDLE>);

impl ConfigurationLock {
    fn acquire(sid: &str) -> windows::core::Result<Self> {
        let name = HSTRING::from(format!("Global\\NovannerByTonyMorony.Autostart.{sid}"));
        // SAFETY: The handle is owned here. Only the successful wait gives
        // ownership of the mutex, which Drop releases on this same thread.
        unsafe {
            let handle = Owned::new(CreateMutexW(None, false, &name)?);
            match WaitForSingleObject(*handle, 10_000) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
                WAIT_TIMEOUT => Err(windows::core::Error::from_hresult(
                    ERROR_TIMEOUT.to_hresult(),
                )),
                _ => Err(windows::core::Error::from_thread()),
            }
        }
    }
}

impl Drop for ConfigurationLock {
    fn drop(&mut self) {
        // SAFETY: This thread acquired the mutex and is releasing it once.
        unsafe {
            let _ = ReleaseMutex(*self.0);
        }
    }
}

fn run_approved() -> bool {
    let mut value = [0u8; 12];
    let mut size = value.len() as u32;
    // SAFETY: The buffer and its size are valid. 2/6 mean enabled in
    // Windows' StartupApproved bookkeeping; anything else (including a
    // third party disabling the entry) is repaired when the user's
    // Settings choice is on, and never touched when it is off.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            STARTUP_APPROVED_RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_BINARY,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
        || status.is_ok()
            && size >= 4
            && matches!(
                u32::from_le_bytes([value[0], value[1], value[2], value[3]]),
                2 | 6
            )
}

fn task_name(sid: &str) -> BSTR {
    BSTR::from(format!("Novanner by TonyMorony ({sid})"))
}

fn legacy_task_name() -> BSTR {
    BSTR::from(format!(
        "Novanner by TonyMorony ({})",
        env::var("USERNAME").unwrap_or_default()
    ))
}

/// Runs `action` on the root folder of the Task Scheduler.
fn with_tasks<T>(
    action: impl FnOnce(&ITaskFolder) -> windows::core::Result<T>,
) -> windows::core::Result<T> {
    // SAFETY: COM is initialized for this call (or already was, on a UI
    // thread) and released after; the service and folder are released first.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_MULTITHREADED);
        if initialized.is_err() && initialized != RPC_E_CHANGED_MODE {
            return Err(windows::core::Error::from_hresult(initialized));
        }
        let result = (|| {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            action(&service.GetFolder(&BSTR::from("\\"))?)
        })();
        if initialized.is_ok() {
            CoUninitialize();
        }
        result
    }
}

fn register_task(exe: &str, sid: &str) -> windows::core::Result<()> {
    register_task_named(&task_name(sid), exe, sid)
}

/// Create-or-update with the full definition: re-registering also
/// re-enables a task a third party disabled and drops any delay or
/// low priority it had picked up.
fn register_task_named(name: &BSTR, exe: &str, sid: &str) -> windows::core::Result<()> {
    let xml = BSTR::from(task_xml(sid, exe));
    with_tasks(|folder| {
        let none = VARIANT::default();
        // SAFETY: All arguments live through the call.
        unsafe {
            folder.RegisterTask(
                name,
                &xml,
                TASK_CREATE_OR_UPDATE.0,
                &none,
                &none,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &none,
            )?;
        }
        Ok(())
    })
}

fn delete_task(folder: &ITaskFolder, name: &BSTR) -> windows::core::Result<()> {
    // SAFETY: The task belongs to the current user and the folder is live.
    match unsafe { folder.DeleteTask(name, 0) } {
        Err(error) if task_missing(&error) => Ok(()),
        result => result,
    }
}

fn task_missing(error: &windows::core::Error) -> bool {
    matches!(error.code(), code if code == ERROR_FILE_NOT_FOUND.to_hresult()
        || code == ERROR_PATH_NOT_FOUND.to_hresult())
}

fn delete_legacy_task(sid: &str) -> windows::core::Result<()> {
    with_tasks(|folder| delete_matching_legacy_task(folder, sid))
}

fn delete_matching_legacy_task(folder: &ITaskFolder, sid: &str) -> windows::core::Result<()> {
    let name = legacy_task_name();
    // SAFETY: Read-only access to the legacy task before deciding ownership.
    let task = match unsafe { folder.GetTask(&name) } {
        Ok(task) => task,
        Err(error) if task_missing(&error) => return Ok(()),
        Err(error) => return Err(error),
    };
    // Retire this user's task even if the executable moved, while protecting
    // a different account whose legacy username happened to collide.
    let mut account = BSTR::new();
    unsafe {
        task.Definition()?.Principal()?.UserId(&mut account)?;
    }
    if account_sid(&account.to_string())? == sid {
        delete_task(folder, &name)?;
    }
    Ok(())
}

/// The task: at this user's sign-in, run `exe` as them, without admin rights,
/// at normal priority (tasks default to below normal), on battery too, with
/// no time limit.
/// Priority 7 is Task Scheduler's normal band (4-6 is below normal):
/// 0.7.0 — the shell replaces the taskbar, so at sign-in it must not
/// queue behind everything else Windows is starting. No <Delay>: the
/// shell itself paints first and defers the heavy work.
fn task_xml(user: &str, exe: &str) -> String {
    let user = escape(user);
    let exe = escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>Novanner by TonyMorony</Author>
    <Description>Starts Novanner by TonyMorony when you sign in. Turn it off in its Settings.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>3</Count>
    </RestartOnFailure>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <Enabled>true</Enabled>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--inicio-automatico</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The user's Settings choice: `Some(true)` on, `Some(false)` turned
/// off on purpose, `None` never chosen (fresh install, or a version
/// from before the marker).
fn marker_state() -> Option<bool> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` describe a valid 4-byte buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            NORBANNER_KEY,
            MARKER_VALUE,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    status.is_ok().then_some(value != 0)
}

/// What the last automatic repair fixed, for Settings › General.
/// Reason strings only: no paths, no account names.
fn last_repair() -> Option<String> {
    registry_string(NORBANNER_KEY, LAST_REPAIR_VALUE).filter(|text| !text.is_empty())
}

fn set_last_repair(text: &str) {
    let _ = set_registry_string(NORBANNER_KEY, LAST_REPAIR_VALUE, text);
}

fn clear_last_repair() {
    let _ = delete_registry_value(NORBANNER_KEY, LAST_REPAIR_VALUE);
}

fn registry_string(key: PCWSTR, value_name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `buffer` and `size` describe a valid buffer of that many bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value_name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    status.is_ok().then(|| {
        let len = (size as usize / 2).saturating_sub(1);
        String::from_utf16_lossy(&buffer[..len.min(buffer.len())])
    })
}

fn set_registry_string(key: PCWSTR, value_name: PCWSTR, text: &str) -> windows::core::Result<()> {
    with_key(key, |key| {
        let value: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `value` lives through the call.
        unsafe {
            let bytes = std::slice::from_raw_parts(value.as_ptr().cast(), value.len() * 2);
            RegSetValueExW(key, value_name, None, REG_SZ, Some(bytes))
        }
    })
}

fn delete_registry_value(key: PCWSTR, value_name: PCWSTR) -> windows::core::Result<()> {
    // SAFETY: Deletes a value of the open key; missing is not an error.
    with_key(key, |key| {
        match unsafe { RegDeleteValueW(key, value_name) } {
            WIN32_ERROR(2) => WIN32_ERROR(0),
            other => other,
        }
    })
}

fn set_marker(on: bool) -> windows::core::Result<()> {
    let mut key = HKEY::default();
    let value = u32::from(on).to_le_bytes();
    // SAFETY: The key is closed before returning; `value` lives through the call.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            NORBANNER_KEY,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let result = RegSetValueExW(key, MARKER_VALUE, None, REG_DWORD, Some(&value));
        let _ = RegCloseKey(key);
        result.ok()
    }
}

/// The command under `Run`, if Novanner has one there.
fn run_value() -> Option<String> {
    registry_string(RUN_KEY, RUN_VALUE)
}

/// Marks the Run entry enabled in Windows' StartupApproved bookkeeping
/// (the same bytes the Settings › Startup toggle writes for "on"), so
/// a third party disabling it there does not silently kill the backup
/// while the user's Novanner choice is on.
fn set_startup_approved() -> windows::core::Result<()> {
    with_key(STARTUP_APPROVED_RUN_KEY, |key| {
        let mut value = [0u8; 12];
        value[0] = 2;
        // SAFETY: `value` lives through the call.
        unsafe { RegSetValueExW(key, RUN_VALUE, None, REG_BINARY, Some(&value)) }
    })
}

fn set_run_value(exe: &str) -> windows::core::Result<()> {
    with_key(RUN_KEY, |key| {
        let command: Vec<u16> = format!("\"{exe}\" {LAUNCH_ARG}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: `command` lives through the call.
        unsafe {
            let bytes = std::slice::from_raw_parts(command.as_ptr().cast(), command.len() * 2);
            RegSetValueExW(key, RUN_VALUE, None, REG_SZ, Some(bytes))
        }
    })
}

fn delete_run_value() -> windows::core::Result<()> {
    delete_registry_value(RUN_KEY, RUN_VALUE)
}

fn with_key(subkey: PCWSTR, action: impl FnOnce(HKEY) -> WIN32_ERROR) -> windows::core::Result<()> {
    let mut key = HKEY::default();
    // SAFETY: The key is closed before returning.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let result = action(key);
        let _ = RegCloseKey(key);
        result.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_xml_should_escape_the_path_and_keep_normal_priority() {
        let xml = task_xml(r"PC\Ana", r"C:\Apps & Tools\norbanner.exe");
        assert!(xml.contains(r"<Command>C:\Apps &amp; Tools\norbanner.exe</Command>"));
        assert!(xml.contains(r"<UserId>PC\Ana</UserId>"));
        assert!(xml.contains("<Priority>7</Priority>"));
        assert!(xml.contains("<LogonTrigger>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains("<RestartOnFailure>"));
        assert!(xml.contains("<Interval>PT1M</Interval>"));
        assert!(xml.contains("<Count>3</Count>"));
        assert!(xml.contains("<Arguments>--inicio-automatico</Arguments>"));
        assert!(xml.contains("<Enabled>true</Enabled>"));
        assert!(!xml.contains("<Delay>"), "no startup delay");
    }

    #[test]
    fn configuration_mutex_serializes_independent_callers()
    -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use std::{sync::mpsc, thread, time::Duration};
        let name = format!("test.{}", std::process::id());
        let lock = ConfigurationLock::acquire(&name)?;
        let (attempt, ready) = mpsc::channel();
        let (send, acquired) = mpsc::channel();
        let other = thread::spawn(
            move || -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
                attempt.send(())?;
                let _lock = ConfigurationLock::acquire(&name)?;
                send.send(())?;
                Ok(())
            },
        );
        ready.recv()?;
        assert!(acquired.recv_timeout(Duration::from_millis(50)).is_err());
        drop(lock);
        acquired.recv_timeout(Duration::from_secs(3))?;
        other
            .join()
            .map_err(|_| std::io::Error::other("mutex test thread panicked"))??;
        Ok(())
    }

    fn task_ok() -> TaskObserved {
        TaskObserved {
            enabled: true,
            path_matches: true,
            arguments_ok: true,
            account_matches: true,
            priority: 7,
            trigger_ok: true,
            restart_ok: true,
        }
    }

    fn run_ok() -> RunObserved {
        RunObserved {
            path_matches: true,
            arguments_ok: true,
            approved: true,
        }
    }

    #[test]
    fn plan_repairs_missing_or_disabled_registrations_when_choice_is_on() {
        // The 0.8.5 case: choice on, task deleted by a third party and
        // no Run backup (the old design deleted it). Both are repaired.
        let p = plan(&Observed {
            marker: Some(true),
            task: None,
            legacy_task: false,
            run: None,
        });
        assert!(p.intent_on && !p.explicit_off);
        assert_eq!(p.task_reasons.len(), 1);
        assert_eq!(p.run_reasons.len(), 1);

        // Disabled task, low priority, Run disabled in Windows.
        let mut task = task_ok();
        task.enabled = false;
        task.priority = 4;
        let mut run = run_ok();
        run.approved = false;
        let p = plan(&Observed {
            marker: Some(true),
            task: Some(task),
            legacy_task: true,
            run: Some(run),
        });
        assert_eq!(p.task_reasons.len(), 2);
        assert_eq!(p.run_reasons.len(), 1);
        assert!(p.remove_legacy);

        // Everything correct: nothing to repair.
        let p = plan(&Observed {
            marker: Some(true),
            task: Some(task_ok()),
            legacy_task: false,
            run: Some(run_ok()),
        });
        assert!(p.task_reasons.is_empty() && p.run_reasons.is_empty());
    }

    #[test]
    fn plan_never_reactivates_an_explicit_off_in_settings() {
        let p = plan(&Observed {
            marker: Some(false),
            task: Some(task_ok()),
            legacy_task: false,
            run: Some(run_ok()),
        });
        assert!(!p.intent_on && p.explicit_off);
        assert!(p.task_reasons.is_empty() && p.run_reasons.is_empty());
        assert!(p.remove_residual, "residual registrations are retired");
    }

    #[test]
    fn plan_without_marker_infers_intent_from_existing_registrations() {
        let fresh = plan(&Observed::default());
        assert!(!fresh.intent_on && !fresh.explicit_off);
        assert!(fresh.task_reasons.is_empty() && fresh.run_reasons.is_empty());

        let legacy = plan(&Observed {
            marker: None,
            task: None,
            legacy_task: false,
            run: Some(run_ok()),
        });
        assert!(legacy.intent_on);
        assert_eq!(legacy.task_reasons.len(), 1, "missing task is recreated");
        assert!(legacy.run_reasons.is_empty());
    }

    #[test]
    fn run_command_parsing_keeps_path_and_launch_argument() {
        let (path, args) = parse_run_command(
            r#""C:\Users\Ana\AppData\Local\Programs\Novanner\novanner.exe" --inicio-automatico"#,
        );
        assert!(path.ends_with(r"Novanner\novanner.exe"));
        assert_eq!(args, LAUNCH_ARG);
        let (path, args) = parse_run_command(r"C:\Old\novanner.exe");
        assert_eq!(path, r"C:\Old\novanner.exe");
        assert_eq!(args, "");
    }

    #[test]
    #[ignore = "Creates, disables, repairs and removes a uniquely named task in Windows Task Scheduler"]
    fn reregistering_reenables_a_disabled_task() -> windows::core::Result<()> {
        let sid = user_sid()?;
        let exe = env::current_exe()?.to_string_lossy().into_owned();
        let name = BSTR::from(format!(
            "Novanner autostart test {} {}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        register_task_named(&name, &exe, &sid)?;
        let checked = (|| -> windows::core::Result<()> {
            let observed = with_tasks(|folder| inspect_task(folder, &name, &exe, &sid))?;
            assert!(observed.is_some_and(|task| task.ok()));
            // A third party disables it; the repair re-registers it.
            with_tasks(|folder| {
                let task = unsafe { folder.GetTask(&name)? };
                unsafe { task.SetEnabled(false.into()) }
            })?;
            let observed = with_tasks(|folder| inspect_task(folder, &name, &exe, &sid))?;
            assert!(observed.is_some_and(|task| !task.enabled));
            register_task_named(&name, &exe, &sid)?;
            let observed = with_tasks(|folder| inspect_task(folder, &name, &exe, &sid))?;
            assert!(observed.is_some_and(|task| task.ok()));
            Ok(())
        })();
        with_tasks(|folder| delete_task(folder, &name))?;
        checked
    }
}
