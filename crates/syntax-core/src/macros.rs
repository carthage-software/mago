#[macro_export]
macro_rules! start_of_identifier {
    () => {
        b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'\x80'..=b'\xff'
    };
}

#[macro_export]
macro_rules! part_of_identifier {
    () => {
        b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'\x80'..=b'\xff'
    };
}

#[macro_export]
macro_rules! start_of_number {
    () => {
        b'0'..=b'9'
    };
}

#[macro_export]
macro_rules! start_of_binary_number {
    () => {
        [b'0', b'B' | b'b', b'0' | b'1']
    };
}

#[macro_export]
macro_rules! start_of_octal_number {
    () => {
        [b'0', b'O' | b'o', b'0'..=b'7']
    };
}

#[macro_export]
macro_rules! start_of_hexadecimal_number {
    () => {
        [b'0', b'X' | b'x', b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F']
    };
}

#[macro_export]
macro_rules! start_of_octal_or_float_number {
    () => {
        [b'0', ..]
    };
}

#[macro_export]
macro_rules! start_of_float_number {
    () => {
        [b'.', ..]
    };
}

#[macro_export]
macro_rules! float_exponent {
    () => {
        [b'e' | b'E']
    };
}

#[macro_export]
macro_rules! float_separator {
    () => {
        [b'.', ..] | [b'e' | b'E', b'-' | b'+', b'0'..=b'9'] | [b'e' | b'E', b'0'..=b'9', ..]
    };
}

#[macro_export]
macro_rules! number_sign {
    () => {
        [b'-' | b'+']
    };
}

#[macro_export]
macro_rules! number_separator {
    () => {
        b'_'
    };
}

/// Helper macro to generate the core walk logic.
#[doc(hidden)]
#[macro_export]
macro_rules! define_walk_body {
    ($walker:ident, $context:ident, $var_name:ident, $code:block) => {
        paste::paste! {
            $walker.[<walk_in_ $var_name>]($var_name, $context);
            $code
            $walker.[<walk_out_ $var_name>]($var_name, $context);
        }
    };
}

/// Helper macro to generate trait methods for the mutable walker.
#[doc(hidden)]
#[macro_export]
macro_rules! gen_mut_trait_methods {
    // This arm matches nodes that have an arena lifetime.
    ('arena, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            fn [<walk_in_ $var_name>](&mut self, $var_name: & $ast $node_type<$arena>, context: &mut C) {}
            #[inline]
            fn [<walk_ $var_name>](&mut self, $var_name: & $ast $node_type<$arena>, $context: &mut C) {
                let $walker = self;
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
            #[inline]
            fn [<walk_out_ $var_name>](&mut self, $var_name: & $ast $node_type<$arena>, context: &mut C) {}
        }
    };
    // This arm matches simple/copy nodes that DO NOT have an arena lifetime.
    (_, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            fn [<walk_in_ $var_name>](&mut self, $var_name: & $ast $node_type, context: &mut C) {}
            #[inline]
            fn [<walk_ $var_name>](&mut self, $var_name: & $ast $node_type, $context: &mut C) {
                let $walker = self;
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
            #[inline]
            fn [<walk_out_ $var_name>](&mut self, $var_name: & $ast $node_type, context: &mut C) {}
        }
    };
}

/// Helper macro to generate trait methods for the immutable walker.
#[doc(hidden)]
#[macro_export]
macro_rules! gen_const_trait_methods {
    // This arm matches nodes that have an arena lifetime.
    ('arena, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            fn [<walk_in_ $var_name>](&self, $var_name: & $ast $node_type<$arena>, context: &mut C) {}
            #[inline]
            fn [<walk_ $var_name>](&self, $var_name: & $ast $node_type<$arena>, $context: &mut C) {
                let $walker = self;
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
            #[inline]
            fn [<walk_out_ $var_name>](&self, $var_name: & $ast $node_type<$arena>, context: &mut C) {}
        }
    };
    // This arm matches simple/copy nodes that DO NOT have an arena lifetime.
    (_, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            fn [<walk_in_ $var_name>](&self, $var_name: & $ast $node_type, context: &mut C) {}
            #[inline]
            fn [<walk_ $var_name>](&self, $var_name: & $ast $node_type, $context: &mut C) {
                let $walker = self;
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
            #[inline]
            fn [<walk_out_ $var_name>](&self, $var_name: & $ast $node_type, context: &mut C) {}
        }
    };
}

/// Helper macro to generate standalone walk functions.
#[doc(hidden)]
#[macro_export]
macro_rules! gen_standalone_funcs {
    // This arm matches nodes that have an arena lifetime.
    ('arena, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            pub fn [<walk_ $var_name _mut>]<$ast, $arena, W, C>($walker: &mut W, $var_name: & $ast $node_type<$arena>, $context: &mut C)
                where W: ?Sized + MutWalker<$ast, $arena, C>
            {
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }

            #[inline]
            pub fn [<walk_ $var_name>]<$ast, $arena, W, C>($walker: &W, $var_name: & $ast $node_type<$arena>, $context: &mut C)
                where W: ?Sized + Walker<$ast, $arena, C>
            {
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
        }
    };
    // This arm matches simple/copy nodes that DO NOT have an arena lifetime.
    (_, $node_type:ty, $var_name:ident, $walker:ident, $context:ident, $ast:lifetime, $arena:lifetime, $code:block) => {
        paste::paste! {
            #[inline]
            pub fn [<walk_ $var_name _mut>]<$ast, $arena, W, C>($walker: &mut W, $var_name: & $ast $node_type, $context: &mut C)
                where W: ?Sized + MutWalker<$ast, $arena, C>
            {
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }

            #[inline]
            pub fn [<walk_ $var_name>]<$ast, $arena, W, C>($walker: &W, $var_name: & $ast $node_type, $context: &mut C)
                where W: ?Sized + Walker<$ast, $arena, C>
            {
                $crate::define_walk_body!($walker, $context, $var_name, $code);
            }
        }
    };
}

/// Macro for generating a walker trait and associated functions for traversing a CST.
#[doc(hidden)]
#[macro_export]
macro_rules! generate_ast_walker {
    (
        using($walker:ident, $context:ident, $ast:lifetime, $arena:lifetime):
        $(
            $prefix:tt $node_type:ty as $var_name:ident => $code:block
        )*
    ) => {
        /// A trait that defines a mutable walker to traverse CST nodes.
        pub trait MutWalker<$ast, $arena, C>: Sync + Send {
            $(
                $crate::gen_mut_trait_methods!($prefix, $node_type, $var_name, $walker, $context, $ast, $arena, $code);
            )*
        }

        /// A trait that defines an immutable walker to traverse CST nodes.
        pub trait Walker<$ast, $arena, C>: Sync + Send {
            $(
                $crate::gen_const_trait_methods!($prefix, $node_type, $var_name, $walker, $context, $ast, $arena, $code);
            )*
        }

        $(
            $crate::gen_standalone_funcs!($prefix, $node_type, $var_name, $walker, $context, $ast, $arena, $code);
        )*
    }
}
