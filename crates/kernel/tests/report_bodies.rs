//! The checker on real bodies: a box, loaded from `topology`'s fixture.

use kernel::{EntityRef, Entry, Inventory, Kind, Report, ReportError};
use numeric::Tolerance;
use topology::{Body, BodyRecord, IdSource, StableId};

const BOX: &str = include_str!("../../topology/examples/data/box.json");

fn load_box() -> Body {
    let record: BodyRecord = serde_json::from_str(BOX).unwrap();
    Body::from_record(&record, IdSource::new(), Tolerance::default()).unwrap()
}

fn ids<T>(entities: &topology::Entities<T>) -> Vec<StableId> {
    let mut ids: Vec<_> = entities
        .iter()
        .map(|(handle, _)| entities.id(handle).unwrap())
        .collect();
    ids.sort();
    ids
}

fn all_kept(body: &Body) -> Report<()> {
    let mut report = Report::new();
    for entity in Inventory::of(body).iter() {
        report.set(entity, Entry::Kept);
    }
    report
}

#[test]
fn inventory_of_a_body() {
    let body = load_box();
    let inventory = Inventory::of(&body);
    assert_eq!(inventory.count(Kind::Vertex), 8);
    assert_eq!(inventory.count(Kind::Edge), 12);
    assert_eq!(inventory.count(Kind::Face), 6);
    // Not the shells, loops and halfedges.
    assert_eq!(inventory.iter().count(), 26);
    for id in ids(body.vertices()) {
        assert!(inventory.contains(EntityRef::vertex(id)));
        assert!(!inventory.contains(EntityRef::edge(id)));
    }
    for id in ids(body.edges()) {
        assert!(inventory.contains(EntityRef::edge(id)));
    }
    for id in ids(body.faces()) {
        assert!(inventory.contains(EntityRef::face(id)));
    }
}

#[test]
fn a_body_kept_whole_passes() {
    let operand = load_box();
    let result = load_box();
    let mut report = all_kept(&operand);
    assert_eq!(
        report.check(&[Inventory::of(&operand)], &Inventory::of(&result), 0),
        Ok(())
    );
    let face = EntityRef::face(ids(operand.faces())[0]);
    report.set(face, Entry::Moved);
    assert_eq!(
        report.check(&[Inventory::of(&operand)], &Inventory::of(&result), 0),
        Ok(())
    );
}

#[test]
fn a_missing_entry_names_the_first_vertex() {
    let operand = load_box();
    let result = load_box();
    let first = EntityRef::vertex(ids(operand.vertices())[0]);
    let mut report: Report<()> = Report::new();
    for (entity, entry) in all_kept(&operand).entries() {
        if entity != first {
            report.set(entity, entry.clone());
        }
    }
    assert_eq!(
        report.check(&[Inventory::of(&operand)], &Inventory::of(&result), 0),
        Err(ReportError::MissingEntry { entity: first })
    );
    let mut report = all_kept(&operand);
    let stranger = EntityRef::face(StableId::new(9999).unwrap());
    report.mark_removed(stranger);
    assert_eq!(
        report.check(&[Inventory::of(&operand)], &Inventory::of(&result), 0),
        Err(ReportError::RemovedNotOperand { entity: stranger })
    );
}

#[test]
fn two_operands_with_the_same_ids() {
    let one = load_box();
    let two = load_box();
    let result = load_box();
    let report = all_kept(&one);
    let first = EntityRef::vertex(ids(one.vertices())[0]);
    assert_eq!(
        report.check(
            &[Inventory::of(&one), Inventory::of(&two)],
            &Inventory::of(&result),
            0
        ),
        Err(ReportError::SharedOperandId { entity: first })
    );
    let empty = Body::new(IdSource::new());
    assert_eq!(
        report.check(
            &[Inventory::of(&one), Inventory::of(&empty)],
            &Inventory::of(&result),
            0
        ),
        Ok(())
    );
}
