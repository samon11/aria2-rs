// Migrated from aria2 test/array_funTest.cc

use aria2_rs::array_fun::{array_and, array_negate, array_size, array_view, ArrayWrapper};

#[test]
fn test_array_negate() {
    let a = [0xaa_u8, 0x55];
    assert_eq!((!array_view(&a))[0], 0x55);
    assert_eq!((!array_view(&a))[1], 0xaa);

    // Double negation: NegateExpr does not implement Not, so the second
    // pass uses the array_negate helper instead of the operator.
    let negated = array_negate(&a);
    let double_negated = array_negate(&negated);
    assert_eq!(double_negated[0], 0xaa);
    assert_eq!(double_negated[1], 0x55);
}

#[test]
fn test_array_and() {
    let a1 = [0xaa_u8, 0x55];
    let a2 = [0x1a_u8, 0x25];

    // a1 & a2
    let and_expr = array_view(&a1) & array_view(&a2);
    assert_eq!(and_expr[0], 0x0a);
    assert_eq!(and_expr[1], 0x05);

    // a1 & ~a2 (mixed expressions use the helper functions, since the
    // operator overloads only combine ArrayView with ArrayView).
    let not_a2 = array_negate(&a2);
    let and_expr = array_and(&a1, &not_a2);
    assert_eq!(and_expr[0], 0xa0);
    assert_eq!(and_expr[1], 0x50);

    // ~a2 & a1
    let and_expr = array_and(&not_a2, &a1);
    assert_eq!(and_expr[0], 0xa0);
    assert_eq!(and_expr[1], 0x50);

    // ~a1 & ~a2
    let not_a1 = array_negate(&a1);
    let and_expr = array_and(&not_a1, &not_a2);
    assert_eq!(and_expr[0], 0x45);
    assert_eq!(and_expr[1], 0x8a);
}

#[test]
fn test_array_length() {
    let ia = [1_i64, 2, 3, 4, 5];
    assert_eq!(array_size(&ia), 5);
    // The C++ test notes that a zero-length array causes compile errors on
    // some old compilers, so it is commented out there as well.
}

/// Mirror of the C++ test helper struct `X`.
#[derive(Clone, Copy, Default)]
struct X {
    m: i32,
}

// The C++ test defines these free functions to verify at compile time that
// an array_wrapper can decay to a (const) pointer. The Rust equivalents
// simply take mutable/immutable references.
fn array_wrapper_const(array: &ArrayWrapper<i32, 10>) {
    assert_eq!(array[9], 9);
}

fn array_ptr_cast(_x: &mut ArrayWrapper<X, 10>) {}

fn array_ptr_const_cast(_x: &ArrayWrapper<X, 10>) {}

#[test]
fn test_array_wrapper() {
    let mut a1 = ArrayWrapper::<i32, 10>::new();
    assert_eq!(a1.size(), 10);
    for i in 0..a1.size() {
        a1[i] = i as i32;
    }
    assert_eq!(a1[9], 9);
    let a2 = a1.clone();
    assert_eq!(a2[9], 9);

    array_wrapper_const(&a2);

    let mut x1 = ArrayWrapper::<X, 10>::new();
    array_ptr_cast(&mut x1);
    array_ptr_const_cast(&x1);
}