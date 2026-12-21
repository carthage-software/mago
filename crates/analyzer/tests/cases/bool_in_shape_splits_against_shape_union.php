<?php

declare(strict_types=1);

final class BoolSplitFoo
{
}

/**
 * @param list{BoolSplitFoo, true}|list{BoolSplitFoo|null, false} $_value
 */
function bool_split_take_list(array $_value): void
{
}

/**
 * @param array{foo: BoolSplitFoo, flag: true}|array{foo: BoolSplitFoo|null, flag: false} $_value
 */
function bool_split_take_shape(array $_value): void
{
}

/**
 * @param list{BoolSplitFoo, bool} $list
 * @param list{BoolSplitFoo|null, bool} $nullable_list
 * @param array{foo: BoolSplitFoo, flag: bool} $shape
 */
function bool_in_shape_splits_against_shape_union(array $list, array $nullable_list, array $shape): void
{
    bool_split_take_list($list);
    bool_split_take_shape($shape);

    // @mago-expect analysis:less-specific-argument
    bool_split_take_list($nullable_list);
}
