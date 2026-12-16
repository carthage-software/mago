<?php

/**
 * @template K of string
 *
 * @param array{known: int, ...<string, int>} $arr
 * @param K $key
 */
function template_key(array $arr, $key): ?int
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    [$key => $value] = $arr;

    return $value;
}

/** @param array{known: int, ...<string, int>} $arr */
function mixed_key(array $arr, mixed $key): ?int
{
    // @mago-expect analysis:possibly-undefined-array-index
    [$key => $value] = $arr;

    return $value;
}

/** @param array{known: int, ...<string, int>} $arr */
function union_key(array $arr, int|string $key): ?int
{
    // @mago-expect analysis:possibly-undefined-array-index
    return $arr[$key];
}
