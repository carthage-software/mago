<?php

declare(strict_types=1);

/**
 * @param array<string, int> $items
 */
function string_key_write_breaks_list_take(array $items): void
{
}

function string_key_write_breaks_list(string $code): void
{
    $data = ['type' => 'x'];
    $data['applied'][$code] = 1;

    string_key_write_breaks_list_take($data['applied']);
}
