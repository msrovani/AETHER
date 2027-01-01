//! Win32 Job Object com `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
//
// Associa processos filhos (e toda a árvore de netos) a um Job Object no
// Windows para que, se o processo pai (`aether-dashboard`) morrer ou o job
// for cancelado/expirar, o kernel encerre toda a árvore sem deixar órfãos.
// Em sistemas não-Windows ou se a criação/associação falhar, devolve `None`
// para que o chamador caia no fallback (`taskkill` / `child.kill()`).

/// Módulo Windows com FFI para Job Object. Contém `unsafe` para chamadas
/// ao kernel32, mas é isolado atrás de #[allow(unsafe_code)] para que o
/// módulo pai não exiba a violação de "zero unsafe outside codec".
#[allow(unsafe_code)]
#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::{AsRawHandle, RawHandle};
    use std::process::Child;
    use std::ptr;

    /// `JobObjectExtendedLimitInformation` (Win32 `JOBOBJECTINFOCLASS`).
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: u32 = 9;
    /// Encerra todos os processos do job quando o último handle é fechado.
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

    #[repr(C)]
    struct JobObjectBasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    struct JobObjectExtendedLimitInformation {
        basic_limit_information: JobObjectBasicLimitInformation,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attrs: *const c_void, name: *const u16) -> RawHandle;
        fn SetInformationJobObject(
            job: RawHandle,
            info_class: u32,
            info: *const c_void,
            info_len: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
        fn TerminateJobObject(job: RawHandle, exit_code: u32) -> i32;
        fn CloseHandle(object: RawHandle) -> i32;
    }

    pub(super) fn create_and_assign(child: &Child) -> Option<RawHandle> {
        // SAFETY: ponteiros nulos criam Job Object anônimo com segurança padrão.
        let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if job.is_null() {
            return None;
        }
        // SAFETY: struct POD `#[repr(C)]` onde zero é representação válida.
        let mut info: JobObjectExtendedLimitInformation = unsafe { zeroed() };
        info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

        // SAFETY: `job` é handle válido e `info` tem o layout/tamanho exatos.
        let ok_info = unsafe {
            SetInformationJobObject(
                job,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                (&info as *const JobObjectExtendedLimitInformation).cast::<c_void>(),
                size_of::<JobObjectExtendedLimitInformation>() as u32,
            )
        };
        if ok_info == 0 {
            // SAFETY: `job` é handle válido não fechado.
            unsafe {
                CloseHandle(job);
            }
            return None;
        }

        let proc_handle = child.as_raw_handle();
        // SAFETY: ambos handles são válidos durante o borrow de `child`.
        let ok_assign = unsafe { AssignProcessToJobObject(job, proc_handle) };
        if ok_assign == 0 {
            // SAFETY: `job` é handle válido não fechado.
            unsafe {
                CloseHandle(job);
            }
            return None;
        }
        Some(job)
    }

    pub(super) fn terminate(job: RawHandle) -> bool {
        if job.is_null() {
            return false;
        }
        // SAFETY: `job` é handle válido de Job Object.
        unsafe { TerminateJobObject(job, 1) != 0 }
    }

    pub(super) fn close(job: RawHandle) {
        if !job.is_null() {
            // SAFETY: `job` é handle válido fechado uma única vez.
            unsafe {
                CloseHandle(job);
            }
        }
    }
}

use std::process::Child;

/// Handle de um Job Object Win32 associado a um processo filho.
/// `Drop` fecha o handle; com `KILL_ON_JOB_CLOSE`, o kernel encerra a árvore.
#[derive(Debug)]
pub struct ChildJob {
    #[cfg(windows)]
    handle: std::os::windows::io::RawHandle,
}

impl ChildJob {
    /// Cria um Job Object com `KILL_ON_JOB_CLOSE` e associa `child` a ele.
    /// Devolve `None` fora do Windows ou se o SO recusar a associação.
    pub fn assign(child: &Child) -> Option<Self> {
        #[cfg(windows)]
        {
            win::create_and_assign(child).map(|handle| Self { handle })
        }
        #[cfg(not(windows))]
        {
            let _ = child;
            None
        }
    }

    /// Encerra todos os processos do job e fecha o handle.
    pub fn terminate(&mut self) -> bool {
        #[cfg(windows)]
        {
            if self.handle.is_null() {
                return false;
            }
            let ok = win::terminate(self.handle);
            win::close(self.handle);
            self.handle = std::ptr::null_mut();
            ok
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

impl Drop for ChildJob {
    fn drop(&mut self) {
        #[cfg(windows)]
        if !self.handle.is_null() {
            win::close(self.handle);
            self.handle = std::ptr::null_mut();
        }
        #[cfg(not(windows))]
        {
            // nada a fazer fora de Windows
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn job_object_associa_e_encerra_filho() {
        use std::process::{Command, Stdio};

        let mut child = Command::new("ping")
            .args(["-n", "15", "127.0.0.1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn ping");
        let mut job = ChildJob::assign(&child).expect("Job Object deve associar filho");
        assert!(job.terminate(), "TerminateJobObject deve sucesseguir");
        let status = child.wait().expect("wait filho após terminate");
        assert!(
            !status.success(),
            "filho deve encerrar com erro após terminate"
        );
    }
}
