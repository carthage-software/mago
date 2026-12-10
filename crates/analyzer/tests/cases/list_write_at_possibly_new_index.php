<?php

declare(strict_types=1);

/**
 * @param list<string> $list
 * @return list<string>
 */
function list_write_at_foreach_key(array $list): array
{
    foreach ($list as $key => $value) {
        $list[$key] = $value . '!';
    }

    return $list;
}

final class ListWriteEntry
{
}

function list_write_entry_is_ready(ListWriteEntry $entry): bool
{
    return (bool) rand(0, 1);
}

/**
 * @param list<ListWriteEntry> $entries
 * @return list<ListWriteEntry>
 */
function list_write_at_foreach_key_after_skip(array $entries): array
{
    foreach ($entries as $key => $entry) {
        if (list_write_entry_is_ready($entry)) {
            continue;
        }

        $entries[$key] = new ListWriteEntry();
    }

    return $entries;
}

/**
 * @param non-empty-list<string> $list
 * @return list<string>
 */
function list_write_at_first_and_last_key(array $list): array
{
    $list[array_key_last($list)] .= '!';
    $list[array_key_first($list)] = 'x';

    return $list;
}

/**
 * @param list<string> $list
 * @return list<string>
 */
function list_write_at_checked_key(array $list, int $key): array
{
    if (isset($list[$key])) {
        $list[$key] = 'x';
    }

    if (array_key_exists($key, $list)) {
        $list[$key] = 'y';
    }

    return $list;
}

/**
 * @return list<int>
 */
function list_write_inside_known_size(): array
{
    $list = [1, 2, 3];
    $list[rand(0, 3)] = 5;

    return $list;
}

/**
 * @param list<string> $list
 * @return list<string>
 */
function list_write_at_missing_key(array $list, int $key): array
{
    if (!isset($list[$key])) {
        $list[$key] = 'x';
    }

    // @mago-expect analysis:invalid-return-statement
    return $list;
}

/**
 * @param list<string> $list
 * @return list<string>
 */
function list_write_at_changed_foreach_key(array $list): array
{
    foreach ($list as $key => $value) {
        $key += 10;
        $list[$key] = $value;
    }

    // @mago-expect analysis:invalid-return-statement
    return $list;
}

/**
 * @return list<int>
 */
function list_write_past_known_size(): array
{
    $list = [1, 2, 3];
    $list[rand(0, 4)] = 5;

    // @mago-expect analysis:invalid-return-statement
    return $list;
}

/**
 * @param array<string, list<string>> $convert
 * @return array<string, list<string>>
 */
function nested_list_write_at_random_key(array $convert, string $outer): array
{
    $convert[$outer][rand(0, 100)] = 'x';

    // @mago-expect analysis:invalid-return-statement
    return $convert;
}

/**
 * @param list<string> $list
 * @return list<string>
 */
function list_write_at_last_key_of_possibly_empty_list(array $list): array
{
    // @mago-expect analysis:possibly-null-array-index
    $list[array_key_last($list)] = 'x';

    // @mago-expect analysis:invalid-return-statement
    return $list;
}
