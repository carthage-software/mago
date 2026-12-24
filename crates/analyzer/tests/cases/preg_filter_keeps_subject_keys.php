<?php

declare(strict_types=1);

/**
 * @param array<'a'|'b', string> $_filtered
 */
function preg_filter_take_keyed(array $_filtered): void
{
}

/**
 * @param array<int, string> $_filtered
 */
function preg_filter_take_int_keyed(array $_filtered): void
{
}

/**
 * @param list<string> $subjects
 */
function preg_filter_keeps_subject_keys(array $subjects): void
{
    preg_filter_take_keyed(preg_filter('/\d/', 'x', ['a' => '1', 'b' => 'c']));
    preg_filter_take_int_keyed(preg_filter('/\d/', 'x', $subjects));
}
