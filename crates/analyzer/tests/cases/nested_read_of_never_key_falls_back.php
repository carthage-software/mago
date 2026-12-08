<?php

declare(strict_types=1);

/** @param array{id?: never, ...<string, string>} $map */
function first_id_char(array $map): string
{
    $first = $map['id'][0] ?? 'none';

    return $first;
}
