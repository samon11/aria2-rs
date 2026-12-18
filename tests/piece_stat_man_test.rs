//! Integration tests for PieceStatMan module (migrated from PieceStatManTest.cc)

use aria2_rs::piece_stat_man::PieceStatMan;

#[test]
fn test_add_piece_stats_index() {
    let mut piece_stat_man = PieceStatMan::new(10, false);
    
    piece_stat_man.add_piece_stats_index(1);
    {
        let order = piece_stat_man.get_order();
        let counts = piece_stat_man.get_counts();
        let expected_counts = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        
        for i in 0..10 {
            assert_eq!(order[i], i);
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
    
    piece_stat_man.add_piece_stats_index(1);
    {
        let counts = piece_stat_man.get_counts();
        let expected_counts = [0, 2, 0, 0, 0, 0, 0, 0, 0, 0];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
    
    piece_stat_man.add_piece_stats_index(3);
    piece_stat_man.add_piece_stats_index(9);
    piece_stat_man.add_piece_stats_index(3);
    piece_stat_man.add_piece_stats_index(0);
    {
        let counts = piece_stat_man.get_counts();
        let expected_counts = [1, 2, 0, 2, 0, 0, 0, 0, 0, 1];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
}

#[test]
fn test_add_piece_stats_bitfield() {
    let mut piece_stat_man = PieceStatMan::new(10, false);
    
    let bitfield = [0xaa, 0x80];
    piece_stat_man.add_piece_stats_bitfield(&bitfield, bitfield.len());
    {
        let counts = piece_stat_man.get_counts();
        let expected_counts = [1, 0, 1, 0, 1, 0, 1, 0, 1, 0];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
    
    piece_stat_man.add_piece_stats_bitfield(&bitfield, bitfield.len());
    {
        let counts = piece_stat_man.get_counts();
        let expected_counts = [2, 0, 2, 0, 2, 0, 2, 0, 2, 0];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
}

#[test]
fn test_update_piece_stats() {
    let mut piece_stat_man = PieceStatMan::new(10, false);
    
    let bitfield = [0xff, 0xc0];
    piece_stat_man.add_piece_stats_bitfield(&bitfield, bitfield.len());
    
    let old_bitfield = [0xf0, 0x00];
    let new_bitfield = [0x1f, 0x00];
    
    piece_stat_man.update_piece_stats(&new_bitfield, new_bitfield.len(), &old_bitfield);
    {
        // idx: 0, 1, 2, 3, 4, 5, 6, 7, 8, 9
        // bf : 1, 1, 1, 1, 1, 1, 1, 1, 1, 1
        // old: 1, 1, 1, 1, 0, 0, 0, 0, 0, 0
        // new: 0, 0, 0, 1, 1, 1, 1, 1, 0, 0
        // ---------------------------------
        // res: 0, 0, 0, 1, 2, 2, 2, 2, 1, 1
        let counts = piece_stat_man.get_counts();
        let expected_counts = [0, 0, 0, 1, 2, 2, 2, 2, 1, 1];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
}

#[test]
fn test_subtract_piece_stats() {
    let mut piece_stat_man = PieceStatMan::new(10, false);
    
    let bitfield = [0xf0, 0x00];
    piece_stat_man.add_piece_stats_bitfield(&bitfield, bitfield.len());
    
    let new_bitfield = [0x3f, 0x00];
    piece_stat_man.subtract_piece_stats(&new_bitfield, new_bitfield.len());
    {
        // idx: 0, 1, 2, 3, 4, 5, 6, 7, 8, 9
        // bf : 1, 1, 1, 1, 0, 0, 0, 0, 0, 0
        // new: 0, 0, 1, 1, 1, 1, 1, 1, 0, 0
        // ---------------------------------
        // res: 1, 1, 0, 0, 0, 0, 0, 0, 0, 0
        let counts = piece_stat_man.get_counts();
        let expected_counts = [1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        
        for i in 0..10 {
            assert_eq!(counts[i], expected_counts[i]);
        }
    }
}