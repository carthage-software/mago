<?php

declare(strict_types=1);

function date_next_year(int $timestamp): string
{
    return (date('Y', $timestamp) + 1) . '-01-01';
}

/**
 * @return numeric-string
 */
function date_compact(): string
{
    return gmdate('Ymd');
}

/**
 * @return non-falsy-string
 */
function date_words(): string
{
    return date('D, d M Y');
}

/**
 * @return numeric-string
 */
function date_weekday(): string
{
    return date('w');
}

/**
 * @return ''
 */
function date_empty(): string
{
    return date('');
}

/**
 * @return non-falsy-string
 */
function date_weekday_may_be_zero(): string
{
    // @mago-expect analysis:invalid-return-statement
    return date('w');
}

/**
 * @return numeric-string
 */
function date_with_separators(): string
{
    // @mago-expect analysis:invalid-return-statement
    return date('Y-m-d');
}
