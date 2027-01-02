#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct BlockContextFlags(u32);

impl BlockContextFlags {
    pub const INSIDE_CONDITIONAL: u32 = 1 << 0;
    pub const INSIDE_ISSET: u32 = 1 << 1;
    pub const INSIDE_UNSET: u32 = 1 << 2;
    pub const INSIDE_GENERAL_USE: u32 = 1 << 3;
    pub const INSIDE_RETURN: u32 = 1 << 4;
    pub const INSIDE_THROW: u32 = 1 << 5;
    pub const INSIDE_ASSIGNMENT: u32 = 1 << 6;
    pub const INSIDE_ASSIGNMENT_OPERATION: u32 = 1 << 7;
    pub const INSIDE_LOOP: u32 = 1 << 8;
    pub const INSIDE_CALL: u32 = 1 << 9;
    pub const INSIDE_TRY: u32 = 1 << 10;
    pub const INSIDE_LOOP_EXPRESSIONS: u32 = 1 << 11;
    pub const INSIDE_NEGATION: u32 = 1 << 12;
    pub const INSIDE_VARIABLE_REFERENCE: u32 = 1 << 13;
    pub const HAS_RETURNED: u32 = 1 << 14;
    pub const COLLECT_INITIALIZATIONS: u32 = 1 << 15;
    pub const CALLS_PARENT_CONSTRUCTOR: u32 = 1 << 16;
    /// Set while analyzing the arguments of an attribute on a class-like declaration. The
    /// class-like is in scope for name resolution, but the arguments are evaluated outside
    /// its body.
    pub const INSIDE_CLASS_LIKE_ATTRIBUTE: u32 = 1 << 18;
    pub const INSIDE_REFERENCE: u32 = 1 << 19;
    /// Set while analyzing the left side of `??`, which reads magic properties through `__get` without `__isset`.
    pub const INSIDE_COALESCE: u32 = 1 << 20;
    pub const HAS_EXTRACTED_VARIABLES: u32 = 1 << 21;
    /// Set by `isset()` and `empty()` for a bare `${$name}` operand, whose name PHP reads without warning.
    pub const QUIET_VARIABLE_NAME: u32 = 1 << 22;
    /// Set while writing back the result of `op=`, `++` or `--`, whose target operands were already evaluated by the read.
    pub const TARGET_OPERANDS_ANALYZED: u32 = 1 << 23;
    pub const READS_LEFT_OPERAND_LAST: u32 = 1 << 24;
    pub const MAY_HAVE_INCLUDED_VARIABLES: u32 = 1 << 25;

    #[inline]
    pub const fn new() -> Self {
        Self(0)
    }

    #[inline]
    pub const fn contains(&self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub fn set(&mut self, flag: u32, value: bool) {
        let mask = (value as u32).wrapping_neg();

        self.0 = (self.0 & !flag) | (flag & mask);
    }

    #[inline]
    pub fn insert(&mut self, flag: u32) {
        self.0 |= flag;
    }

    #[inline]
    pub fn remove(&mut self, flag: u32) {
        self.0 &= !flag;
    }

    #[inline(always)]
    pub const fn inside_conditional(&self) -> bool {
        self.contains(Self::INSIDE_CONDITIONAL)
    }

    #[inline(always)]
    pub const fn inside_isset(&self) -> bool {
        self.contains(Self::INSIDE_ISSET)
    }

    #[inline(always)]
    pub const fn inside_unset(&self) -> bool {
        self.contains(Self::INSIDE_UNSET)
    }

    #[inline(always)]
    pub const fn inside_general_use(&self) -> bool {
        self.contains(Self::INSIDE_GENERAL_USE)
    }

    #[inline(always)]
    pub const fn inside_return(&self) -> bool {
        self.contains(Self::INSIDE_RETURN)
    }

    #[inline(always)]
    pub const fn inside_throw(&self) -> bool {
        self.contains(Self::INSIDE_THROW)
    }

    #[inline(always)]
    pub const fn inside_assignment(&self) -> bool {
        self.contains(Self::INSIDE_ASSIGNMENT)
    }

    #[inline(always)]
    pub const fn inside_assignment_operation(&self) -> bool {
        self.contains(Self::INSIDE_ASSIGNMENT_OPERATION)
    }

    #[inline(always)]
    pub const fn target_operands_analyzed(&self) -> bool {
        self.contains(Self::TARGET_OPERANDS_ANALYZED)
    }

    #[inline(always)]
    pub const fn inside_loop(&self) -> bool {
        self.contains(Self::INSIDE_LOOP)
    }

    #[inline(always)]
    pub const fn inside_call(&self) -> bool {
        self.contains(Self::INSIDE_CALL)
    }

    #[inline(always)]
    pub const fn inside_try(&self) -> bool {
        self.contains(Self::INSIDE_TRY)
    }

    #[inline(always)]
    pub const fn inside_loop_expressions(&self) -> bool {
        self.contains(Self::INSIDE_LOOP_EXPRESSIONS)
    }

    #[inline(always)]
    pub const fn inside_negation(&self) -> bool {
        self.contains(Self::INSIDE_NEGATION)
    }

    #[inline(always)]
    pub const fn inside_variable_reference(&self) -> bool {
        self.contains(Self::INSIDE_VARIABLE_REFERENCE)
    }

    #[inline(always)]
    pub const fn has_returned(&self) -> bool {
        self.contains(Self::HAS_RETURNED)
    }

    #[inline(always)]
    pub const fn collect_initializations(&self) -> bool {
        self.contains(Self::COLLECT_INITIALIZATIONS)
    }

    #[inline(always)]
    pub const fn calls_parent_constructor(&self) -> bool {
        self.contains(Self::CALLS_PARENT_CONSTRUCTOR)
    }

    #[inline(always)]
    pub const fn inside_class_like_attribute(&self) -> bool {
        self.contains(Self::INSIDE_CLASS_LIKE_ATTRIBUTE)
    }

    #[inline(always)]
    pub const fn inside_reference(&self) -> bool {
        self.contains(Self::INSIDE_REFERENCE)
    }

    #[inline(always)]
    pub const fn inside_coalesce(&self) -> bool {
        self.contains(Self::INSIDE_COALESCE)
    }

    #[inline(always)]
    pub fn set_inside_conditional(&mut self, value: bool) {
        self.set(Self::INSIDE_CONDITIONAL, value);
    }

    #[inline(always)]
    pub fn set_inside_isset(&mut self, value: bool) {
        self.set(Self::INSIDE_ISSET, value);
    }

    #[inline(always)]
    pub fn set_inside_unset(&mut self, value: bool) {
        self.set(Self::INSIDE_UNSET, value);
    }

    #[inline(always)]
    pub fn set_inside_general_use(&mut self, value: bool) {
        self.set(Self::INSIDE_GENERAL_USE, value);
    }

    #[inline(always)]
    pub fn set_inside_return(&mut self, value: bool) {
        self.set(Self::INSIDE_RETURN, value);
    }

    #[inline(always)]
    pub fn set_inside_throw(&mut self, value: bool) {
        self.set(Self::INSIDE_THROW, value);
    }

    #[inline(always)]
    pub fn set_inside_assignment(&mut self, value: bool) {
        self.set(Self::INSIDE_ASSIGNMENT, value);
    }

    #[inline(always)]
    pub fn set_inside_assignment_operation(&mut self, value: bool) {
        self.set(Self::INSIDE_ASSIGNMENT_OPERATION, value);
    }

    #[inline(always)]
    pub fn set_target_operands_analyzed(&mut self, value: bool) {
        self.set(Self::TARGET_OPERANDS_ANALYZED, value);
    }

    #[inline(always)]
    pub fn set_reads_left_operand_last(&mut self, value: bool) {
        self.set(Self::READS_LEFT_OPERAND_LAST, value);
    }

    #[inline]
    pub fn take_reads_left_operand_last(&mut self) -> bool {
        let value = self.contains(Self::READS_LEFT_OPERAND_LAST);
        self.remove(Self::READS_LEFT_OPERAND_LAST);
        value
    }

    #[inline(always)]
    pub fn set_inside_loop(&mut self, value: bool) {
        self.set(Self::INSIDE_LOOP, value);
    }

    #[inline(always)]
    pub fn set_inside_call(&mut self, value: bool) {
        self.set(Self::INSIDE_CALL, value);
    }

    #[inline(always)]
    pub fn set_inside_try(&mut self, value: bool) {
        self.set(Self::INSIDE_TRY, value);
    }

    #[inline(always)]
    pub fn set_inside_loop_expressions(&mut self, value: bool) {
        self.set(Self::INSIDE_LOOP_EXPRESSIONS, value);
    }

    #[inline(always)]
    pub fn set_inside_negation(&mut self, value: bool) {
        self.set(Self::INSIDE_NEGATION, value);
    }

    #[inline(always)]
    pub fn set_inside_variable_reference(&mut self, value: bool) {
        self.set(Self::INSIDE_VARIABLE_REFERENCE, value);
    }

    #[inline(always)]
    pub fn set_has_returned(&mut self, value: bool) {
        self.set(Self::HAS_RETURNED, value);
    }

    #[inline(always)]
    pub fn set_collect_initializations(&mut self, value: bool) {
        self.set(Self::COLLECT_INITIALIZATIONS, value);
    }

    #[inline(always)]
    pub fn set_calls_parent_constructor(&mut self, value: bool) {
        self.set(Self::CALLS_PARENT_CONSTRUCTOR, value);
    }

    #[inline(always)]
    pub fn set_inside_class_like_attribute(&mut self, value: bool) {
        self.set(Self::INSIDE_CLASS_LIKE_ATTRIBUTE, value);
    }

    #[inline(always)]
    pub fn set_inside_reference(&mut self, value: bool) {
        self.set(Self::INSIDE_REFERENCE, value);
    }

    #[inline]
    pub fn set_inside_coalesce(&mut self, value: bool) {
        self.set(Self::INSIDE_COALESCE, value);
    }

    #[inline(always)]
    pub const fn has_extracted_variables(&self) -> bool {
        self.contains(Self::HAS_EXTRACTED_VARIABLES)
    }

    #[inline]
    pub fn set_has_extracted_variables(&mut self, value: bool) {
        self.set(Self::HAS_EXTRACTED_VARIABLES, value);
    }

    #[inline(always)]
    pub const fn may_have_included_variables(&self) -> bool {
        self.contains(Self::MAY_HAVE_INCLUDED_VARIABLES)
    }

    #[inline]
    pub fn set_may_have_included_variables(&mut self, value: bool) {
        self.set(Self::MAY_HAVE_INCLUDED_VARIABLES, value);
    }

    #[inline]
    pub fn inherit_unknown_variables(&mut self, other: Self) {
        self.0 |= other.0 & (Self::HAS_EXTRACTED_VARIABLES | Self::MAY_HAVE_INCLUDED_VARIABLES);
    }
}
