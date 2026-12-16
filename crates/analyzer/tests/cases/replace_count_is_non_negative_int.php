<?php

/**
 * @return list<non-negative-int>
 */
function replacements(string $text): array
{
    $changes = -1;
    str_replace('a', 'b', $text, $changes);
    $changes2 = -1;
    str_ireplace('a', 'b', $text, $changes2);
    $changes3 = -1;
    preg_filter('/a/', 'b', $text, -1, $changes3);
    $changes4 = -1;
    preg_replace_callback('/a/', static fn(array $m): string => $m[0] ?? '', $text, -1, $changes4);
    $old = 'old';
    str_replace('a', 'b', $text, $old);

    return [$changes, $changes2, $changes3, $changes4, $old];
}
