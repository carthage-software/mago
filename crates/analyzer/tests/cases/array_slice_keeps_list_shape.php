<?php

declare(strict_types=1);

/** @return list{'b', 'c'} */
function array_slice_tail(): array
{
    return array_slice(['a', 'b', 'c'], 1);
}

/** @return list{'a', 'b'} */
function array_slice_head(): array
{
    return array_slice(['a', 'b', 'c'], 0, 2);
}

/** @return list{'c'} */
function array_slice_negative_offset(): array
{
    return array_slice(['a', 'b', 'c'], -1);
}

/** @return array{1: 'b', 2: 'c'} */
function array_slice_preserved_keys(): array
{
    return array_slice(['a', 'b', 'c'], 1, null, true);
}
