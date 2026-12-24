<?php

declare(strict_types=1);

/** @return list{0: string, 1?: 3} */
function count_chars_string_and_maybe_mode(): array
{
    return ['a'];
}

function count_chars_return_type_follows_the_mode(string $string): int
{
    $unique = count_chars($string, 3);
    $counts = count_chars(...count_chars_string_and_maybe_mode());
    if (is_string($counts)) {
        return strlen($counts) + strlen($unique);
    }

    $present = count_chars($string, 1);
    if ($present === []) {
        return 0;
    }

    return count($counts) + count($present);
}
