<?php

declare(strict_types=1);

/**
 * @param 'st'|'nd'|'rd'|'th' $_suffix
 */
function date_take_suffix(string $_suffix): void
{
}

/**
 * @param ' '|'-' $_separator
 */
function date_take_separator(string $_separator): void
{
}

function date_suffix_and_literal_formats(DateTimeImmutable $date, int $timestamp): void
{
    date_take_suffix($date->format('S'));
    date_take_suffix(date('S'));
    date_take_separator(date($timestamp ? ' ' : '-'));
    date_take_separator(gmdate('\-'));
}
