//! 組字區的顯示樣式：app 照這裡的設定畫出組字區的底線。

use std::sync::atomic::{AtomicUsize, Ordering};

use windows::core::{implement, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, S_FALSE};
use windows::Win32::UI::TextServices::*;

use crate::ATTRIBUTE_INPUT;

fn input_attribute() -> TF_DISPLAYATTRIBUTE {
    TF_DISPLAYATTRIBUTE {
        crText: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
        crBk: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
        lsStyle: TF_LS_DOT,
        fBoldLine: false.into(),
        crLine: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
        bAttr: TF_ATTR_INPUT,
    }
}

#[implement(ITfDisplayAttributeInfo)]
pub struct InputAttribute;

impl ITfDisplayAttributeInfo_Impl for InputAttribute_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(ATTRIBUTE_INPUT)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("注英組字區"))
    }

    fn GetAttributeInfo(&self, attribute: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if attribute.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe { *attribute = input_attribute() };
        Ok(())
    }

    fn SetAttributeInfo(&self, _attribute: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

/// 只有一種樣式的列舉。
#[implement(IEnumTfDisplayAttributeInfo)]
pub struct AttributeList {
    index: AtomicUsize,
}

impl AttributeList {
    pub fn new() -> AttributeList {
        AttributeList { index: AtomicUsize::new(0) }
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for AttributeList_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(AttributeList { index: AtomicUsize::new(self.index.load(Ordering::Relaxed)) }.into())
    }

    fn Next(&self, count: u32, items: *mut Option<ITfDisplayAttributeInfo>, fetched: *mut u32) -> Result<()> {
        let mut n = 0u32;
        while n < count && self.index.load(Ordering::Relaxed) == 0 {
            unsafe { *items.add(n as usize) = Some(InputAttribute.into()) };
            self.index.store(1, Ordering::Relaxed);
            n += 1;
        }
        if !fetched.is_null() {
            unsafe { *fetched = n };
        }
        if n == count {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }

    fn Reset(&self) -> Result<()> {
        self.index.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn Skip(&self, count: u32) -> Result<()> {
        if count > 0 {
            self.index.store(1, Ordering::Relaxed);
        }
        Ok(())
    }
}
