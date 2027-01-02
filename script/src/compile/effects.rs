use crate::code::Op;

#[expect(clippy::too_many_lines)]
pub(super) const fn of(op: Op) -> i32 {
    match op {
        Op::Undefined
        | Op::Null
        | Op::True
        | Op::False
        | Op::Hole
        | Op::Int(_)
        | Op::Number(_)
        | Op::Text(_)
        | Op::Big(_)
        | Op::Double
        | Op::Local(_)
        | Op::LocalChecked(_)
        | Op::Cell(_)
        | Op::CellChecked(_)
        | Op::Captured(_)
        | Op::CapturedType(_)
        | Op::CapturedRaw(_)
        | Op::Global(_)
        | Op::GlobalType(_)
        | Op::DeleteGlobal(_)
        | Op::GetKeep(_)
        | Op::GetItemKeep
        | Op::GetPrivateKeep
        | Op::GetParentKeep
        | Op::NewObject
        | Op::Closure(_)
        | Op::NewPrivate(_)
        | Op::This
        | Op::NewTarget
        | Op::OwnFunction
        | Op::Home
        | Op::Arguments
        | Op::RestArguments(_)
        | Op::Next(_)
        | Op::NextAsync(_)
        | Op::NextOrNothing(_)
        | Op::RestOf(_)
        | Op::CloseAsync(_)
        | Op::NextKey(_)
        | Op::Template(_)
        | Op::Pattern(_)
        | Op::ModuleAbout
        | Op::Class(_) => 1,
        Op::DoubleTwo => 2,
        Op::Pop
        | Op::SetLocal(_)
        | Op::SetCell(_)
        | Op::SetCellChecked(_)
        | Op::SetCaptured(_)
        | Op::InitCaptured(_)
        | Op::SetGlobal(_)
        | Op::InitGlobal(_)
        | Op::DeclareFunction(_)
        | Op::Set(_)
        | Op::GetItem
        | Op::Delete
        | Op::GetPrivate
        | Op::HasPrivate
        | Op::Append
        | Op::AppendAll
        | Op::Define(_)
        | Op::SetPrototype
        | Op::CopyAll
        | Op::Add
        | Op::Subtract
        | Op::Multiply
        | Op::Divide
        | Op::Rest
        | Op::Power
        | Op::BitAnd
        | Op::BitOr
        | Op::BitXor
        | Op::ShiftLeft
        | Op::ShiftRight
        | Op::ShiftRightPlain
        | Op::Less
        | Op::LessOrEqual
        | Op::More
        | Op::MoreOrEqual
        | Op::Same
        | Op::NotSame
        | Op::Equal
        | Op::NotEqual
        | Op::In
        | Op::InstanceOf
        | Op::JumpIf(_)
        | Op::JumpUnless(_)
        | Op::JumpIfKeep(_)
        | Op::JumpUnlessKeep(_)
        | Op::JumpIfPresent(_)
        | Op::JumpIfDefined(_)
        | Op::NewAll
        | Op::InitFields
        | Op::SetFields
        | Op::SetHomeOf
        | Op::Return
        | Op::Throw
        | Op::Iterate(_)
        | Op::IterateAsync(_)
        | Op::Keys(_)
        | Op::CheckClosed
        | Op::RefuseSecond => -1,
        Op::SetItem
        | Op::SetPrivate
        | Op::DefinePrivate
        | Op::PrivateMethod(_)
        | Op::GetParent
        | Op::DefineItem
        | Op::DefineMethod(_)
        | Op::CallAll
        | Op::CallParent
        | Op::ReturnFromChild => -2,
        Op::SetParent => -3,
        Op::Concat(count) | Op::NewArray(count) => 1 - count.cast_signed(),
        Op::Call(count) => -1 - count.cast_signed(),
        Op::New(count) | Op::CopyRest(count) => -count.cast_signed(),
        _ => 0,
    }
}
