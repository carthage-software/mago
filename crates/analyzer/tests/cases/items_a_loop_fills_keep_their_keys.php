<?php

declare(strict_types=1);

/**
 * @return list<array{id: string, count: int}>
 */
function loop_filled_rows(): array
{
    return [];
}

/**
 * @return array<string, array{count: int, owner: stdClass}>
 */
function fill_checked_by_key_exists(): array
{
    $owner = new stdClass();
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (array_key_exists($id, $items)) {
            $items[$id]['count'] += $row['count'];
        } else {
            $items[$id] = ['owner' => $owner, 'count' => $row['count']];
        }
    }

    return $items;
}

/**
 * @return array<string, array{count: int, owner: stdClass}>
 */
function fill_checked_by_isset(): array
{
    $owner = new stdClass();
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (isset($items[$id])) {
            $items[$id]['count']++;
        } else {
            $items[$id] = ['owner' => $owner, 'count' => $row['count']];
        }
    }

    return $items;
}

/**
 * @return array<string, array{total: array{count: int, first: string}}>
 */
function fill_checked_by_inner_key_exists(): array
{
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (isset($items[$id]) && array_key_exists('total', $items[$id])) {
            if ($items[$id]['total']['first'] === 'a') {
                continue;
            }
        } else {
            $items[$id]['total'] = ['count' => 1, 'first' => $id];
        }

        $items[$id]['total']['count']++;
    }

    return $items;
}

function fill_with_null(): int
{
    $length = 0;
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (array_key_exists($id, $items) && array_key_exists('total', $items[$id])) {
            $length += strlen($items[$id]['total']['first']); // @mago-expect analysis:null-argument
        } else {
            $items[$id]['total'] = ['count' => 1, 'first' => null];
        }
    }

    return $length;
}

/**
 * @return array<string, array{count: int, extra: int}>
 */
function fill_extra_key_in_one_branch(): array
{
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (array_key_exists($id, $items)) {
            $items[$id]['extra'] = 1;
        } else {
            $items[$id] = ['count' => $row['count']];
        }
    }

    return $items; // @mago-expect analysis:invalid-return-statement
}

function write_only_when_already_set(): void
{
    $items = [];
    foreach (loop_filled_rows() as $row) {
        $id = $row['id'];
        if (isset($items[$id])) {
            $items[$id]['count'] = 1;
        }
    }
}
