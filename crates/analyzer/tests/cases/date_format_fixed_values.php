<?php

declare(strict_types=1);

/**
 * @return 'Mon'|'Tue'|'Wed'|'Thu'|'Fri'|'Sat'|'Sun'
 */
function short_day(DateTimeImmutable $date): string
{
    return $date->format('D');
}

/**
 * @return 'am'|'pm'
 */
function meridiem(): string
{
    return date('a');
}

/**
 * @return '1'|'2'|'3'|'4'|'5'|'6'|'7'
 */
function iso_day(DateTimeInterface $date): string
{
    return $date->format('N');
}

/**
 * @return '0'|'1'
 */
function leap_or_dst(DateTime $date, bool $leap): string
{
    return date_format($date, $leap ? 'L' : 'I');
}

/**
 * @return 'am'|'pm'
 */
function not_a_fixed_format(): string
{
    // @mago-expect analysis:invalid-return-statement
    return gmdate('ymd');
}
