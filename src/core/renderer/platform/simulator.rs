//! Keeps the iOS Simulator from aborting when wgpu opens a Metal device.
//!
//! wgpu probes indirect command buffers on every Metal device it opens, and the Simulator's
//! `MTLSimDevice` aborts the process on that call where a device without them returns nil.
//! `patch_simulator` makes the call return nil there, so the probe fails and wgpu draws
//! a multi-draw one draw at a time, as it does on every device it doesn't probe.

use std::mem::transmute;
use std::ptr::null_mut;

use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;

/// `newIndirectCommandBufferWithDescriptor:maxCommandCount:options:` as C sees it.
type Constructor =
    extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, usize, usize) -> *mut AnyObject;

/// Makes `MTLSimDevice` answer nil for an indirect command buffer, in the whole process.
/// It runs after an adapter is found, which loads the class, and a second run changes nothing.
pub(crate) fn patch_simulator() {
    let Some(class) = AnyClass::get(c"MTLSimDevice") else {
        return;
    };
    let selector = sel!(newIndirectCommandBufferWithDescriptor:maxCommandCount:options:);
    let Some(method) = class.instance_method(selector) else {
        return;
    };
    // SAFETY: `refuse` takes the method's receiver, selector and three arguments,
    // and its nil is the answer of a device that can't make the buffer.
    unsafe { method.set_implementation(transmute::<Constructor, Imp>(refuse)) };
}

/// Answers nil for every indirect command buffer.
extern "C-unwind" fn refuse(
    _device: *mut AnyObject,
    _selector: Sel,
    _descriptor: *mut AnyObject,
    _count: usize,
    _options: usize,
) -> *mut AnyObject {
    null_mut()
}
