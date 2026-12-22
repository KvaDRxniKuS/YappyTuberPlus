//! Experimental renderer- and UI-independent JSON project history.
//!
//! This is not wired to the application, file IO, project validation or the
//! runtime. JSON remains authoritative so fields unknown to the editing code
//! are not silently discarded. Transactions retain inverse changes, not a full
//! project snapshot; no arbitrary object or history count is imposed here.
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Field(String),
    Index(usize),
}

pub type Path = Vec<Segment>;

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Replaces an existing value. Empty path replaces the complete root object.
    Replace { path: Path, value: Value },
    /// Adds a missing object member or inserts at an array index (including len).
    Insert { path: Path, value: Value },
    /// Removes an existing object member or array entry; root removal is invalid.
    Remove { path: Path },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRoot,
    EmptyTransaction,
    Conflict { expected: u64, current: u64 },
    RevisionExhausted,
    InvalidPath,
    MissingValue,
    AlreadyExists,
    NothingToUndo,
    NothingToRedo,
    /// An unexpected internal failure during rollback: refuse subsequent writes.
    RollbackFailed,
    Poisoned,
}

/// An authoritative document and its private history. Every successful edit,
/// undo or redo increments the revision; rejected operations do not.
pub struct ProjectHistory {
    document: Value,
    revision: u64,
    undo: Vec<Vec<Edit>>,
    redo: Vec<Vec<Edit>>,
    poisoned: bool,
}

impl ProjectHistory {
    pub fn new(document: Value) -> Result<Self, Error> {
        if !document.is_object() { return Err(Error::InvalidRoot); }
        Ok(Self { document, revision: 0, undo: Vec::new(), redo: Vec::new(), poisoned: false })
    }
    pub fn document(&self) -> &Value { &self.document }
    pub fn revision(&self) -> u64 { self.revision }
    pub fn can_undo(&self) -> bool { !self.poisoned && !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.poisoned && !self.redo.is_empty() }
    pub fn is_poisoned(&self) -> bool { self.poisoned }

    fn check(&self, expected: u64) -> Result<(), Error> {
        if self.poisoned { return Err(Error::Poisoned); }
        if expected != self.revision { return Err(Error::Conflict { expected, current: self.revision }); }
        if self.revision == u64::MAX { return Err(Error::RevisionExhausted); }
        Ok(())
    }

    pub fn commit(&mut self, expected: u64, edits: Vec<Edit>) -> Result<u64, Error> {
        self.check(expected)?;
        if edits.is_empty() { return Err(Error::EmptyTransaction); }
        let inverse = apply_transaction(&mut self.document, edits).map_err(|err| {
            if err == Error::RollbackFailed { self.poisoned = true; }
            err
        })?;
        self.undo.push(inverse);
        self.redo.clear();
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn undo(&mut self, expected: u64) -> Result<u64, Error> {
        self.check(expected)?;
        let edits = self.undo.pop().ok_or(Error::NothingToUndo)?;
        // A successful history entry was generated against this exact document.
        // A failure indicates an internal invariant violation, not a user error.
        match apply_transaction(&mut self.document, edits) {
            Ok(inverse) => { self.redo.push(inverse); self.revision += 1; Ok(self.revision) }
            Err(_) => { self.poisoned = true; Err(Error::RollbackFailed) }
        }
    }

    pub fn redo(&mut self, expected: u64) -> Result<u64, Error> {
        self.check(expected)?;
        let edits = self.redo.pop().ok_or(Error::NothingToRedo)?;
        match apply_transaction(&mut self.document, edits) {
            Ok(inverse) => { self.undo.push(inverse); self.revision += 1; Ok(self.revision) }
            Err(_) => { self.poisoned = true; Err(Error::RollbackFailed) }
        }
    }
}

fn parent_mut<'a>(root: &'a mut Value, path: &[Segment]) -> Result<&'a mut Value, Error> {
    let mut current = root;
    for segment in path {
        current = match (current, segment) {
            (Value::Object(map), Segment::Field(key)) => map.get_mut(key).ok_or(Error::MissingValue)?,
            (Value::Array(array), Segment::Index(index)) => array.get_mut(*index).ok_or(Error::MissingValue)?,
            _ => return Err(Error::InvalidPath),
        };
    }
    Ok(current)
}

/// On success returns an edit that restores exactly the previous value.
fn apply_edit(root: &mut Value, edit: Edit) -> Result<Edit, Error> {
    match edit {
        Edit::Replace { path, value } if path.is_empty() => {
            if !value.is_object() { return Err(Error::InvalidRoot); }
            let old = std::mem::replace(root, value);
            Ok(Edit::Replace { path, value: old })
        }
        Edit::Replace { path, value } => {
            let target = parent_mut(root, &path)?;
            let old = std::mem::replace(target, value);
            Ok(Edit::Replace { path, value: old })
        }
        Edit::Insert { path, value } => {
            let (last, parent) = path.split_last().ok_or(Error::InvalidPath)?;
            match (parent_mut(root, parent)?, last) {
                (Value::Object(map), Segment::Field(key)) => {
                    if map.contains_key(key) { return Err(Error::AlreadyExists); }
                    map.insert(key.clone(), value);
                }
                (Value::Array(array), Segment::Index(index)) => {
                    if *index > array.len() { return Err(Error::MissingValue); }
                    array.insert(*index, value);
                }
                _ => return Err(Error::InvalidPath),
            }
            Ok(Edit::Remove { path })
        }
        Edit::Remove { path } => {
            let (last, parent) = path.split_last().ok_or(Error::InvalidPath)?;
            let value = match (parent_mut(root, parent)?, last) {
                (Value::Object(map), Segment::Field(key)) => map.remove(key).ok_or(Error::MissingValue)?,
                (Value::Array(array), Segment::Index(index)) => {
                    if *index >= array.len() { return Err(Error::MissingValue); }
                    array.remove(*index)
                }
                _ => return Err(Error::InvalidPath),
            };
            Ok(Edit::Insert { path, value })
        }
    }
}

fn apply_transaction(root: &mut Value, edits: Vec<Edit>) -> Result<Vec<Edit>, Error> {
    let mut inverse = Vec::with_capacity(edits.len());
    for edit in edits {
        match apply_edit(root, edit) {
            Ok(back) => inverse.push(back),
            Err(err) => {
                for back in inverse.into_iter().rev() {
                    if apply_edit(root, back).is_err() { return Err(Error::RollbackFailed); }
                }
                return Err(err);
            }
        }
    }
    inverse.reverse();
    Ok(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn f(key: &str) -> Segment { Segment::Field(key.into()) }
    fn i(index: usize) -> Segment { Segment::Index(index) }
    fn replace(path: Path, value: Value) -> Edit { Edit::Replace { path, value } }
    fn insert(path: Path, value: Value) -> Edit { Edit::Insert { path, value } }
    fn remove(path: Path) -> Edit { Edit::Remove { path } }

    #[test]
    fn multi_edit_undo_redo_preserves_unknown_fields_and_order() {
        let original=json!({"objects":[{"id":"a","x":1,"future":{"nested":[1,2]}},{"id":"b"}],"unknown":[true,null]});
        let mut h=ProjectHistory::new(original.clone()).unwrap();
        assert_eq!(h.commit(0,vec![replace(vec![f("objects"),i(0),f("x")],json!(5)),insert(vec![f("objects"),i(1)],json!({"id":"new"})),remove(vec![f("objects"),i(2)])]),Ok(1));
        let changed=h.document().clone();
        assert_eq!(changed["objects"],json!([{"id":"a","x":5,"future":{"nested":[1,2]}},{"id":"new"}]));
        assert_eq!(changed["unknown"],original["unknown"]);
        assert_eq!(h.undo(1),Ok(2));assert_eq!(h.document(),&original);
        assert_eq!(h.redo(2),Ok(3));assert_eq!(h.document(),&changed);
    }
    #[test]
    fn failure_rolls_back_prior_edits_without_changing_history_or_revision() {
        let original=json!({"items":[1,2],"extra":"keep"});let mut h=ProjectHistory::new(original.clone()).unwrap();
        let err=h.commit(0,vec![insert(vec![f("items"),i(0)],json!(0)),remove(vec![f("items"),i(9)])]);
        assert_eq!(err,Err(Error::MissingValue));assert_eq!(h.document(),&original);assert_eq!(h.revision(),0);
        assert!(!h.can_undo());assert!(!h.can_redo());assert!(!h.is_poisoned());
    }
    #[test]
    fn stale_revision_never_mutates_and_new_commit_discards_redo() {
        let mut h=ProjectHistory::new(json!({"x":1})).unwrap();
        h.commit(0,vec![replace(vec![f("x")],json!(2))]).unwrap();
        assert_eq!(h.undo(0),Err(Error::Conflict{expected:0,current:1}));assert_eq!(h.document()["x"],2);
        h.undo(1).unwrap();assert!(h.can_redo());
        h.commit(2,vec![replace(vec![f("x")],json!(3))]).unwrap();assert!(!h.can_redo());
        assert_eq!(h.redo(3),Err(Error::NothingToRedo));
    }
    #[test]
    fn root_and_invalid_paths_do_not_destroy_data() {
        let mut h=ProjectHistory::new(json!({"x":{"y":1}})).unwrap();
        assert_eq!(h.commit(0,vec![replace(vec![],json!([]))]),Err(Error::InvalidRoot));
        assert_eq!(h.commit(0,vec![remove(vec![])]),Err(Error::InvalidPath));
        assert_eq!(h.commit(0,vec![insert(vec![f("x")],json!(7))]),Err(Error::AlreadyExists));
        assert_eq!(h.commit(0,vec![replace(vec![f("x"),i(0)],json!(7))]),Err(Error::InvalidPath));
        assert_eq!(h.document(),&json!({"x":{"y":1}}));
        h.commit(0,vec![replace(vec![],json!({"new":true}))]).unwrap();
        h.undo(1).unwrap();assert_eq!(h.document(),&json!({"x":{"y":1}}));
    }
    #[test]
    fn failed_commit_preserves_redo_and_array_insertion_boundaries() {
        let mut h=ProjectHistory::new(json!({"a":[1,2]})).unwrap();
        h.commit(0,vec![insert(vec![f("a"),i(2)],json!(3))]).unwrap();
        h.undo(1).unwrap();
        let before=h.document().clone();
        assert_eq!(h.commit(2,vec![replace(vec![f("a"),i(0)],json!(7)),insert(vec![f("a"),i(9)],json!(0))]),Err(Error::MissingValue));
        assert_eq!(h.document(),&before);assert_eq!(h.revision(),2);assert!(h.can_redo());
        h.redo(2).unwrap();assert_eq!(h.document()["a"],json!([1,2,3]));
    }
    #[test]
    fn many_objects_and_repeated_undo_redo_remain_independent() {
        let objects:Vec<Value>=(0..1300).map(|n|json!({"id":n,"x":0,"future":{"kept":true}})).collect();
        let original=json!({"objects":objects});let mut h=ProjectHistory::new(original.clone()).unwrap();
        let edits=(0..1300).map(|n|replace(vec![f("objects"),i(n),f("x")],json!(n))).collect();
        h.commit(0,edits).unwrap();assert_eq!(h.document()["objects"][1299]["x"],1299);
        for expected in [1,3,5] {
            h.undo(expected).unwrap();assert_eq!(h.document(),&original);
            h.redo(expected+1).unwrap();assert_eq!(h.document()["objects"][1299]["x"],1299);
        }
    }
    #[test]
    fn multiple_changes_to_same_array_are_reversed_in_correct_order() {
        let mut h=ProjectHistory::new(json!({"a":[1,2,3]})).unwrap();
        h.commit(0,vec![remove(vec![f("a"),i(0)]),insert(vec![f("a"),i(1)],json!(9)),replace(vec![f("a"),i(2)],json!(8))]).unwrap();
        assert_eq!(h.document()["a"],json!([2,9,8]));
        h.undo(1).unwrap();assert_eq!(h.document()["a"],json!([1,2,3]));
        h.redo(2).unwrap();assert_eq!(h.document()["a"],json!([2,9,8]));
    }
}
