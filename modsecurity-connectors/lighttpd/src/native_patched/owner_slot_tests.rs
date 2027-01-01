// SPDX-License-Identifier: Apache-2.0
//! Original V2 Box-slot lifecycle assertions; std only.

struct OwnerDrop(std::rc::Rc<std::cell::Cell<usize>>);
impl Drop for OwnerDrop {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn rejected_registration_drops_local_owner_without_publishing_or_touching_foreign_entry() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut slot = std::ptr::null_mut();
    let foreign = std::cell::Cell::new(17);
    let result = unsafe {
        super::publish_request_owner(&mut slot, Box::new(OwnerDrop(drops.clone())), || {
            assert_eq!(foreign.get(), 17);
            -1
        })
    };
    assert_eq!(result, Err(()));
    assert!(slot.is_null());
    assert_eq!(drops.get(), 1);
    assert_eq!(foreign.get(), 17);
}

#[test]
fn reset_rejection_clears_own_slot_finishes_once_and_preserves_foreign_entry() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let finishes = std::cell::Cell::new(0);
    let foreign = std::cell::Cell::new(23);
    let mut slot = std::ptr::null_mut();
    unsafe {
        super::publish_request_owner(&mut slot, Box::new(OwnerDrop(drops.clone())), || 0).unwrap();
        assert_eq!(
            super::reset_request_owner::<OwnerDrop>(
                &mut slot,
                || {
                    assert_eq!(foreign.get(), 23);
                    -1
                },
                |owner| {
                    finishes.set(finishes.get() + 1);
                    drop(owner);
                    Ok(())
                }
            ),
            Err(())
        );
        assert!(slot.is_null());
        assert_eq!(
            super::reset_request_owner::<OwnerDrop>(
                &mut slot,
                || -1,
                |_| { panic!("cleared owner must not finish twice") }
            ),
            Err(())
        );
    }
    assert_eq!((finishes.get(), drops.get(), foreign.get()), (1, 1, 23));
}

#[test]
fn normal_reset_unregisters_before_finishing_and_never_owns_a_published_slot() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let order = std::cell::RefCell::new(Vec::new());
    let mut slot = std::ptr::null_mut();
    unsafe {
        super::publish_request_owner(&mut slot, Box::new(OwnerDrop(drops.clone())), || 0).unwrap();
        super::reset_request_owner::<OwnerDrop>(
            &mut slot,
            || {
                order.borrow_mut().push("unregister");
                0
            },
            |owner| {
                order.borrow_mut().push("finish");
                drop(owner);
                Ok(())
            },
        )
        .unwrap();
    }
    assert!(slot.is_null());
    assert_eq!(*order.borrow(), ["unregister", "finish"]);
    assert_eq!(drops.get(), 1);
}

#[test]
fn failing_finish_still_drops_the_taken_owner_after_slot_clear() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut slot = std::ptr::null_mut();
    unsafe {
        super::publish_request_owner(&mut slot, Box::new(OwnerDrop(drops.clone())), || 0).unwrap();
        assert_eq!(
            super::reset_request_owner::<OwnerDrop>(&mut slot, || 0, |_owner| Err(())),
            Err(())
        );
    }
    assert!(slot.is_null());
    assert_eq!(drops.get(), 1);
}
