<?php

declare(strict_types=1);

/**
 * @param array{0: int, 1: string} $pair
 * @param array{0?: int, 1?: string} $partial
 */
function array_is_list_on_shapes_with_list_keys(array $pair, array $partial): void
{
    if (array_is_list($pair)) {
        echo 'list';
    }

    if (!array_is_list($partial)) {
        echo 'not a list';
    }
}

/** @param array{0: int} $single */
function array_is_list_on_single_zero_key(array $single): void
{
    if (array_is_list($single)) { // @mago-expect analysis:redundant-condition-given-docblock-type,redundant-condition-given-docblock-type
        echo 'list';
    }
}

/** @param list{int, string} $list */
function array_is_list_on_list_shape(array $list): void
{
    if (array_is_list($list)) { // @mago-expect analysis:redundant-condition-given-docblock-type,redundant-condition-given-docblock-type
        echo 'list';
    }
}

array_is_list_on_shapes_with_list_keys([1 => 'a', 0 => 1], [1 => 'a']);
