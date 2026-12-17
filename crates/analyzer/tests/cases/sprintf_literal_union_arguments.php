<?php

declare(strict_types=1);

/**
 * @param 1|2|5 $number
 *
 * @return '1-1'|'2-1'|'5-1'
 */
function sprintf_int_union(int $number): string
{
    return sprintf('%d-%d', $number, 1);
}

/**
 * @param 'a'|'b' $letter
 * @param 1|2 $number
 *
 * @return 'a01'|'a02'|'b01'|'b02'
 */
function sprintf_two_unions(string $letter, int $number): string
{
    return sprintf('%s%02d', $letter, $number);
}

/**
 * @param 'a'|'b' $letter
 *
 * @return 'a!'|'b!'
 */
function sprintf_ignores_unused_argument(string $letter, int $unused): string
{
    return sprintf('%s!', $letter, $unused);
}

/**
 * @param 1|2|3|4|5|6|7 $day
 *
 * @return '11'
 */
function sprintf_too_many_combinations(int $day): string
{
    // @mago-expect analysis:invalid-return-statement
    return sprintf('%d%d', $day, $day);
}
