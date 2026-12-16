#[cfg(windows)]
mod candidate_ui;
#[cfg(windows)]
mod guid;
#[cfg(windows)]
mod langbar;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod tsf;

#[cfg(windows)]
mod win_exports {
    use crate::guid::CLSID_CANTO_INPUT;
    use crate::register::{register_server, unregister_server};
    use crate::tsf::CantoTextService;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows::core::{implement, IUnknown, Interface, GUID, HRESULT};
    use windows::Win32::Foundation::{
        BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, HMODULE, S_FALSE,
        S_OK,
    };
    use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
    use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

    static DLL_MODULE: AtomicIsize = AtomicIsize::new(0);

    #[implement(IClassFactory)]
    struct CantoClassFactory;

    impl IClassFactory_Impl for CantoClassFactory_Impl {
        fn CreateInstance(
            &self,
            punkouter: Option<&IUnknown>,
            riid: *const GUID,
            ppvobject: *mut *mut c_void,
        ) -> windows::core::Result<()> {
            if ppvobject.is_null() || riid.is_null() {
                return Err(E_INVALIDARG.into());
            }
            unsafe {
                *ppvobject = std::ptr::null_mut();
            }
            if punkouter.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let hmod = HMODULE(DLL_MODULE.load(Ordering::Relaxed) as *mut c_void);
            let svc: IUnknown = CantoTextService::new(hmod).into();
            unsafe { svc.query(riid, ppvobject).ok() }
        }

        fn LockServer(&self, _flock: BOOL) -> windows::core::Result<()> {
            Ok(())
        }
    }

    #[no_mangle]
    pub extern "system" fn DllMain(
        hinst: HMODULE,
        reason: u32,
        _reserved: *mut c_void,
    ) -> BOOL {
        if reason == DLL_PROCESS_ATTACH {
            DLL_MODULE.store(hinst.0 as isize, Ordering::Relaxed);
        }
        BOOL(1)
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllGetClassObject(
        rclsid: *const GUID,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return E_INVALIDARG;
        }
        *ppv = std::ptr::null_mut();
        if *rclsid != CLSID_CANTO_INPUT {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = CantoClassFactory.into();
        factory.query(riid, ppv)
    }

    #[no_mangle]
    pub extern "system" fn DllCanUnloadNow() -> HRESULT {
        S_FALSE
    }

    #[no_mangle]
    pub extern "system" fn DllRegisterServer() -> HRESULT {
        let hmod = HMODULE(DLL_MODULE.load(Ordering::Relaxed) as *mut c_void);
        match register_server(hmod) {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        }
    }

    #[no_mangle]
    pub extern "system" fn DllUnregisterServer() -> HRESULT {
        match unregister_server() {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        }
    }
}
