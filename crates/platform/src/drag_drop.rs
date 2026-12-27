//! Native Win32 OLE Drag-and-Drop (`DoDragDrop` with `CF_HDROP` + `SHCreateStdEnumFmtEtc`)
//! so screenshots and files drop cleanly into Chrome, Brave, Edge, WhatsApp, Discord,
//! Slack, VS Code, Explorer, and T3 Code.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{implement, Error, Result, BOOL, HRESULT};
use windows::Win32::Foundation::{
    DATA_S_SAMEFORMATETC, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
    DV_E_FORMATETC, E_NOTIMPL, GlobalFree, HGLOBAL, POINT, S_OK,
};
use windows::Win32::System::Com::{
    IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, DATADIR_GET, DVASPECT_CONTENT,
    FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, CF_HDROP,
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{SHCreateStdEnumFmtEtc, DROPFILES};

static IN_DRAG: AtomicBool = AtomicBool::new(false);

struct OleGuard(bool);
impl Drop for OleGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                OleUninitialize();
            }
        }
    }
}

struct DragReentrancyGuard;
impl Drop for DragReentrancyGuard {
    fn drop(&mut self) {
        IN_DRAG.store(false, Ordering::SeqCst);
    }
}

#[implement(IDropSource)]
struct SimpleDropSource;

impl IDropSource_Impl for SimpleDropSource_Impl {
    fn QueryContinueDrag(&self, fescapepressed: BOOL, grfkeystate: MODIFIERKEYS_FLAGS) -> HRESULT {
        // Cancel on Escape or Right Mouse Button (`MK_RBUTTON = 0x0002`)
        if fescapepressed.as_bool() || (grfkeystate.0 & 0x0002) != 0 {
            return DRAGDROP_S_CANCEL;
        }
        // Drop when Left Mouse Button (`MK_LBUTTON = 0x0001`) is released
        if (grfkeystate.0 & 0x0001) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[implement(IDataObject)]
struct FileDataObject {
    path_utf16: Vec<u16>,
}

impl FileDataObject {
    fn hdrop_formatetc() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    fn build_hdrop(&self) -> Result<HGLOBAL> {
        let header_size = std::mem::size_of::<DROPFILES>();
        let chars_bytes = (self.path_utf16.len() + 2) * std::mem::size_of::<u16>();
        let total_bytes = header_size + chars_bytes;
        unsafe {
            let hglobal = GlobalAlloc(GHND, total_bytes)?;
            let ptr = GlobalLock(hglobal) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(Some(hglobal));
                return Err(Error::from(DV_E_FORMATETC));
            }
            let df = ptr as *mut DROPFILES;
            (*df).pFiles = header_size as u32;
            (*df).pt = POINT { x: 0, y: 0 };
            (*df).fNC = BOOL(0);
            (*df).fWide = BOOL(1);
            let dst = ptr.add(header_size) as *mut u16;
            std::ptr::copy_nonoverlapping(self.path_utf16.as_ptr(), dst, self.path_utf16.len());
            *dst.add(self.path_utf16.len()) = 0;
            *dst.add(self.path_utf16.len() + 1) = 0;
            let _ = GlobalUnlock(hglobal);
            Ok(hglobal)
        }
    }

    fn is_hdrop(fmt: *const FORMATETC) -> bool {
        if fmt.is_null() {
            return false;
        }
        unsafe {
            let f = &*fmt;
            f.cfFormat == CF_HDROP.0
                && (f.tymed & (TYMED_HGLOBAL.0 as u32)) != 0
                && f.dwAspect == DVASPECT_CONTENT.0
        }
    }
}

impl IDataObject_Impl for FileDataObject_Impl {
    fn GetData(&self, pformatetcin: *const FORMATETC) -> Result<STGMEDIUM> {
        if !FileDataObject::is_hdrop(pformatetcin) {
            return Err(Error::from(DV_E_FORMATETC));
        }
        let hglobal = self.build_hdrop()?;
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: hglobal },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
        if FileDataObject::is_hdrop(pformatetc) {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        pformatetcin: *const FORMATETC,
        pformatetcout: *mut FORMATETC,
    ) -> HRESULT {
        if !pformatetcout.is_null() && !pformatetcin.is_null() {
            unsafe {
                *pformatetcout = *pformatetcin;
                (*pformatetcout).ptd = std::ptr::null_mut();
            }
        }
        DATA_S_SAMEFORMATETC
    }

    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn EnumFormatEtc(&self, dwdirection: u32) -> Result<IEnumFORMATETC> {
        if dwdirection == DATADIR_GET.0 as u32 {
            let fmts = [FileDataObject::hdrop_formatetc()];
            unsafe { SHCreateStdEnumFmtEtc(&fmts) }
        } else {
            Err(Error::from(E_NOTIMPL))
        }
    }

    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: windows::core::Ref<'_, windows::Win32::System::Com::IAdviseSink>,
    ) -> Result<u32> {
        Err(Error::from(E_NOTIMPL))
    }

    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(Error::from(E_NOTIMPL))
    }
}

/// Starts a synchronous OLE file drag operation for `path`.
/// Returns `true` ONLY when the file was genuinely accepted by a drop target (`effect != DROPEFFECT_NONE`).
pub fn start_file_drag(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    if IN_DRAG.swap(true, Ordering::SeqCst) {
        return false;
    }
    let _reentry = DragReentrancyGuard;
    let path_utf16: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    unsafe {
        let ole_ok = OleInitialize(None).is_ok();
        if !ole_ok {
            return false;
        }
        let _ole = OleGuard(true);
        let data_obj: IDataObject = FileDataObject { path_utf16 }.into();
        let drop_src: IDropSource = SimpleDropSource.into();
        let mut effect = DROPEFFECT(0);
        let hr = DoDragDrop(
            &data_obj,
            &drop_src,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
            &mut effect,
        );
        hr == DRAGDROP_S_DROP && effect.0 != 0
    }
}
