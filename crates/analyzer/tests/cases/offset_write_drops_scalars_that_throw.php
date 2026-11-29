<?php

declare(strict_types=1);

/**
 * @param array<string, string>|int $data
 *
 * @return array<string, string>
 */
function offset_write_on_array_or_int(array|int $data): array
{
    $data['foo'] = 'a';

    return $data;
}

/**
 * @param array<string, string>|false $data
 *
 * @return array<string, string>
 */
function offset_write_on_array_or_false(array|false $data): array
{
    $data['foo'] = 'a';

    return $data;
}
