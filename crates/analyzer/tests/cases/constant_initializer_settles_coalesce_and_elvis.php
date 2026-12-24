<?php

declare(strict_types=1);

const COALESCE_NULL = null;
const COALESCE_OF_NULL = COALESCE_NULL ?? 5;
const ELVIS_OF_ZERO = 0 ?: 5;
const COALESCE_OF_STRING = 'x' ?? 'y';
const TERNARY_OF_TRUE = true ? 'a' : 'b';

/**
 * @return 5
 */
function coalesce_of_null(): int
{
    return COALESCE_OF_NULL;
}

/**
 * @return 5
 */
function elvis_of_zero(): int
{
    return ELVIS_OF_ZERO;
}

/**
 * @return 'x'
 */
function coalesce_of_string(): string
{
    return COALESCE_OF_STRING;
}

/**
 * @return 'a'
 */
function ternary_of_true(): string
{
    return TERNARY_OF_TRUE;
}
