// Migrated from aria2 test/IndexedListTest.cc

use aria2_rs::indexed_list::{IndexedList, OffsetMode};

fn check_order(list: &IndexedList<i32, i32>, expected: &[i32]) {
    let got: Vec<i32> = list.iter().copied().collect();
    assert_eq!(got, expected);
}

/// Pushes 5 elements to the back and verifies get(i) and iteration order.
#[test]
fn test_push_back() {
    let a = [1, 2, 3, 4, 5];
    let mut list = IndexedList::new();
    for i in 0..5 {
        assert!(list.push_back(i, a[i as usize]));
    }
    for i in 0..5 {
        assert_eq!(*list.get(&i).unwrap(), a[i as usize]);
    }
    let mut ai = 0;
    for v in list.iter() {
        assert_eq!(*v, a[ai]);
        ai += 1;
    }
}

/// Pushes 5 elements to the front and verifies reversed iteration order.
#[test]
fn test_push_front() {
    let a = [1, 2, 3, 4, 5];
    let mut list = IndexedList::new();
    for i in 0..5 {
        assert!(list.push_front(i, a[i as usize]));
    }
    for i in 0..5 {
        assert_eq!(*list.get(&i).unwrap(), a[i as usize]);
    }
    let mut ai = 4i64;
    for v in list.iter() {
        assert_eq!(*v, a[ai as usize]);
        ai -= 1;
    }
}

/// Removes elements by key and verifies the list shrinks and shifts correctly.
#[test]
fn test_remove() {
    let a = [1, 2, 3, 4, 5];
    let mut list = IndexedList::new();
    for i in 0..5 {
        list.push_back(i, a[i as usize]);
    }
    for i in 0..5 {
        assert!(list.remove(&i));
        assert_eq!(list.size(), (5 - i - 1) as usize);
        for j in (i + 1)..5 {
            assert_eq!(*list.get(&j).unwrap(), a[j as usize]);
        }
    }
}

/// Erases elements from the front and verifies remaining elements keep order.
#[test]
fn test_erase() {
    let a = [1, 2, 3, 4, 5];
    let mut list = IndexedList::new();
    for i in 0..5 {
        list.push_back(i, a[i as usize]);
    }
    let mut p = 0usize;
    while !list.is_empty() {
        list.erase(0);
        p += 1;
        for (idx, v) in list.iter().enumerate() {
            assert_eq!(*v, a[p + idx]);
        }
    }
    assert!(list.is_empty());
}

/// Pops elements from the front and verifies the list shrinks correctly.
#[test]
fn test_pop_front() {
    let a = [1, 2, 3, 4, 5];
    let mut list = IndexedList::new();
    for i in 0..5 {
        list.push_back(i, a[i as usize]);
    }
    for i in 0..5 {
        assert!(list.pop_front());
        assert_eq!(list.size(), (5 - i - 1) as usize);
        for j in (i + 1)..5 {
            assert_eq!(*list.get(&j).unwrap(), a[j as usize]);
        }
    }
}

/// Tests move() with OFFSET_MODE_SET, OFFSET_MODE_CUR, and OFFSET_MODE_END.
#[test]
fn test_move() {
    let a = [0, 1, 2, 3, 4];
    let mut list = IndexedList::new();
    for i in 0..5 {
        list.push_back(i, a[i as usize]);
    }
    // Non-existent key.
    assert_eq!(list.move_elem(&100, 0, OffsetMode::Set), -1);

    // OFFSET_MODE_SET
    assert_eq!(list.move_elem(&0, 0, OffsetMode::Set), 0);
    check_order(&list, &[0, 1, 2, 3, 4]);

    assert_eq!(list.move_elem(&1, 4, OffsetMode::Set), 4);
    check_order(&list, &[0, 2, 3, 4, 1]);

    assert_eq!(list.move_elem(&2, 3, OffsetMode::Set), 3);
    check_order(&list, &[0, 3, 4, 2, 1]);

    assert_eq!(list.move_elem(&2, 1, OffsetMode::Set), 1);
    check_order(&list, &[0, 2, 3, 4, 1]);

    assert_eq!(list.move_elem(&1, 0, OffsetMode::Set), 0);
    check_order(&list, &[1, 0, 2, 3, 4]);

    assert_eq!(list.move_elem(&3, 2, OffsetMode::Set), 2);
    check_order(&list, &[1, 0, 3, 2, 4]);

    assert_eq!(list.move_elem(&0, 5, OffsetMode::Set), 4);
    check_order(&list, &[1, 3, 2, 4, 0]);

    // OFFSET_MODE_CUR
    assert_eq!(list.move_elem(&1, 1, OffsetMode::Cur), 1);
    check_order(&list, &[3, 1, 2, 4, 0]);

    assert_eq!(list.move_elem(&1, 2, OffsetMode::Cur), 3);
    check_order(&list, &[3, 2, 4, 1, 0]);

    assert_eq!(list.move_elem(&1, -1, OffsetMode::Cur), 2);
    check_order(&list, &[3, 2, 1, 4, 0]);

    assert_eq!(list.move_elem(&1, -1233, OffsetMode::Cur), 0);
    check_order(&list, &[1, 3, 2, 4, 0]);

    assert_eq!(list.move_elem(&1, 8733, OffsetMode::Cur), 4);
    check_order(&list, &[3, 2, 4, 0, 1]);

    // OFFSET_MODE_END
    assert_eq!(list.move_elem(&0, -1, OffsetMode::End), 3);
    check_order(&list, &[3, 2, 4, 0, 1]);

    assert_eq!(list.move_elem(&0, -2, OffsetMode::End), 2);
    check_order(&list, &[3, 2, 0, 4, 1]);

    assert_eq!(list.move_elem(&0, -8733, OffsetMode::End), 0);
    check_order(&list, &[0, 3, 2, 4, 1]);

    assert_eq!(list.move_elem(&3, 0, OffsetMode::End), 4);
    check_order(&list, &[0, 2, 4, 1, 3]);

    assert_eq!(list.move_elem(&0, 1000, OffsetMode::End), 4);
    check_order(&list, &[2, 4, 1, 3, 0]);

    assert_eq!(list.move_elem(&4, 2, OffsetMode::Set), 2);
    check_order(&list, &[2, 1, 4, 3, 0]);
}

/// get() returns None for missing keys and the value for existing keys.
#[test]
fn test_get() {
    let mut list = IndexedList::new();
    list.push_back(123, 1000);
    list.push_back(1, 1);
    assert!(list.get(&1000).is_none());
    assert_eq!(*list.get(&123).unwrap(), 1000);
}

/// Inserts elements at specific positions; duplicate keys are rejected.
#[test]
fn test_insert() {
    let a: Vec<i32> = (0..10).collect();
    let mut list = IndexedList::new();
    // Empty list: dest=1 is out of range.
    assert!(list.insert(1, 0, a[5]).is_none());

    let p = list.insert(0, 5, a[5]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[5]);
    let p = list.insert(1, 3, a[3]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[3]);
    let p = list.insert(1, 4, a[4]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[4]);
    let p = list.insert(0, 9, a[9]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[9]);
    check_order(&list, &[9, 5, 4, 3]);

    // Insert at current front position, then at end.
    let p = list.insert(0, 2, a[2]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[2]);
    let p = list.insert(list.size(), 1, a[1]).unwrap();
    assert_eq!(*list.get_at(p).unwrap(), a[1]);
    check_order(&list, &[2, 9, 5, 4, 3, 1]);

    // Duplicate key 2 is rejected.
    assert!(list.insert(list.size(), 2, a[2]).is_none());
}

/// Inserts a range using a key function generating unique keys.
#[test]
fn test_insert_key_func() {
    let s = ["a", "b", "c", "d"];
    let mut list: IndexedList<i32, &str> = IndexedList::new();
    let mut n = 0i32;

    list.insert_range(0, |_| {
        let k = n;
        n += 1;
        k
    }, &s);
    assert_eq!(list.size(), 4);
    for i in 0..4 {
        assert_eq!(*list.get(&i).unwrap(), s[i as usize]);
    }

    list.insert_range(2, |_| {
        let k = n;
        n += 1;
        k
    }, &s);
    assert_eq!(list.size(), 8);
    for i in 4..8 {
        assert_eq!(*list.get(&i).unwrap(), s[(i - 4) as usize]);
    }
    let order: Vec<&str> = list.iter().copied().collect();
    assert_eq!(order, vec!["a", "b", "a", "b", "c", "d", "c", "d"]);

    // Third insert uses KeyFunc(2*slen-1) = KeyFunc(7): key 7 already exists,
    // so only keys 8,9,10 (b,c,d) insert.
    n = 7;
    list.insert_range(0, |_| {
        let k = n;
        n += 1;
        k
    }, &s);
    assert_eq!(list.size(), 11);
    let order: Vec<&str> = list.iter().copied().collect();
    assert_eq!(&order[..4], &["b", "c", "d", "a"]);
}

/// Exercises the access patterns mirroring the C++ iterator test.
#[test]
fn test_iterator() {
    let a: Vec<i32> = (0..10).collect();
    let mut list = IndexedList::new();
    for i in 0..10 {
        assert!(list.push_back(i, a[i as usize]));
    }
    assert_eq!(list.size(), 10);
    // operator*() / operator[] at begin and middle.
    assert_eq!(*list.get_at(0).unwrap(), a[0]);
    assert_eq!(*list.get_at(4).unwrap(), a[4]);
    // Increment from begin.
    let mut itr = list.iter();
    assert_eq!(*itr.next().unwrap(), a[0]);
    assert_eq!(*itr.next().unwrap(), a[1]);
    let rest: Vec<i32> = itr.copied().collect();
    assert_eq!(rest, &a[2..]);
    // Full iteration order.
    let order: Vec<i32> = list.iter().copied().collect();
    assert_eq!(order, a);
}

/// Removes odd elements; only even-numbered values remain in order.
#[test]
fn test_remove_if() {
    let a: Vec<i32> = (0..10).collect();
    let mut list = IndexedList::new();
    for i in 0..10 {
        assert!(list.push_back(i, a[i as usize]));
    }
    list.remove_if(|&v| v % 2 == 1);
    assert_eq!(list.size(), 5);
    for i in 0..5 {
        assert_eq!(*list.get_at(i).unwrap(), (i * 2) as i32);
    }
}
