<?php

declare(strict_types=1);

namespace ShapeEntryMadeByAWriteUnderOneOfSeveralKeys;

/** @param 'a'|'x' $key */
function append(string $key): void
{
    $lists = ['a' => [1]];
    $lists[$key][] = 2;

    \Mago\confirm($lists, "array{'a': non-empty-list<int(1)|int(2)>, 'x'?: non-empty-list<int(2)>}");
}

/** @param 'a'|'x' $key */
function set(string $key): bool
{
    $rows = ['a' => ['first' => 1]];
    $rows[$key]['n'] = 2;

    \Mago\confirm($rows, "array{'a': array{'first': int(1), 'n'?: int(2)}, 'x'?: array{'n': int(2)}}");

    return isset($rows[$key]['first']);
}

/** @param list<'open'|'closed'> $states */
function group(array $states): string
{
    $groups = ['open' => ['label' => 'Open']];
    foreach ($states as $state) {
        $groups[$state]['items'][] = 1;
    }

    \Mago\confirm($groups['closed'] ?? null, "array{'items': non-empty-list<int(1)>}|null");

    return $groups['open']['label'];
}

/** @param 'a'|'x' $key */
function read_the_written_entry(string $key): void
{
    $rows = ['a' => ['first' => 1]];
    $rows[$key]['n'] = 2;

    \Mago\confirm($rows[$key], "array{'first'?: int(1), 'n': int(2)}");
}

/** @param 0|1 $index */
function write_one_of_two_rows(int $index): void
{
    $rows = [['one' => 1], ['two' => 2]];
    $rows[$index]['n'] = 3;

    \Mago\confirm($rows, "list{array{'n'?: int(3), 'one': int(1)}, array{'n'?: int(3), 'two': int(2)}}");
}
