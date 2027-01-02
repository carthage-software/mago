<?php

declare(strict_types=1);

/** @param list<string> $parts */
function counted(array $parts): string
{
    if (!$parts[0]) {
        return count($parts) === 0 ? 'missing' : 'falsy';
    }

    return 'truthy';
}

/** @param list<string> $parts */
function set(array $parts): string
{
    if (!$parts[0]) {
        return isset($parts[0]) ? 'falsy' : 'missing';
    }

    return 'truthy';
}

/** @param list<string> $parts */
function compared_with_null(array $parts): string
{
    if (!$parts[0]) {
        echo $parts[0] === null ? 'missing' : 'falsy';
        echo is_null($parts[0]) ? 'missing' : 'falsy';

        return $parts[0];
    }

    return 'truthy';
}

/** @param list<string> $parts */
function emptiness(array $parts): string
{
    if ($parts[0] === '') {
        return 'blank';
    }

    if (!is_numeric($parts[0])) {
        echo !$parts ? 'missing' : 'a word';
        echo empty($parts) ? 'missing' : 'a word';
        echo $parts === [] ? 'missing' : 'a word';

        return $parts[0];
    }

    return 'a number';
}

/** @param array<string, string|int> $row */
function defaulted(array $row): string|int
{
    if (!is_string($row['x'])) {
        return $row['x'] ?? 'missing';
    }

    return $row['x'];
}

/** @param array<string, string|int> $row */
function key_exists_in_a_copy(array $row): string
{
    if (!is_string($row['x'])) {
        $copy = $row;

        return array_key_exists('x', $copy) ? 'number' : 'missing';
    }

    return 'string';
}

/** @param array<string, string|int> $row */
function keeps_the_type_after_a_presence_check(array $row): int
{
    if (!is_string($row['x'])) {
        $copy = $row;
        echo isset($row['x']) ? 'number' : 'missing';
        echo array_key_exists('x', $copy) ? 'number' : 'missing';

        return $row['x'] + $copy['x'];
    }

    return 0;
}

/** @param array<string, array<string, string>> $map */
function nested(array $map): string
{
    if (!$map['x']['y']) {
        return isset($map['x']) ? 'falsy' : 'missing';
    }

    return 'truthy';
}

function mixed_container(mixed $data): string
{
    /** @mago-expect analysis:mixed-array-access */
    if (!$data['x']) {
        return isset($data['x']) ? 'falsy' : 'missing';
    }

    return 'truthy';
}

/** @param array<string, string> $row */
function created_by_default(array $row): string
{
    if (!$row['x']) {
        $row['x'] ??= 'default';
    }

    return $row['x'];
}

/** @param list<string> $parts */
function drained(array $parts): int
{
    $dropped = 0;
    while (!$parts[0]) {
        if (count($parts) === 0) {
            break;
        }

        array_shift($parts);
        $dropped++;
    }

    return $dropped;
}

/** @param list<string> $parts */
function pushed(array $parts): string
{
    if (!$parts[0]) {
        $parts[] = 'word';

        return $parts[0] === 'word' ? 'was missing' : 'falsy';
    }

    return 'truthy';
}

/** @param list<string> $parts */
function shifted(array $parts): string
{
    if (!$parts[0] && !$parts[1]) {
        array_shift($parts);

        return count($parts) === 0 ? 'missing' : 'falsy';
    }

    return 'truthy';
}

/** @param array<string, string> $row */
function conditional_return_types(array $row): string
{
    if (!$row['x']) {
        echo sizeof($row) === 0 ? 'missing' : 'falsy';
        echo reset($row) === false ? 'missing' : 'falsy';

        return array_key_last($row) === null ? 'missing' : 'falsy';
    }

    return 'truthy';
}

final class Parts
{
    /** @param array<string, list<string>> $parts */
    public function __construct(
        private array $parts,
    ) {}

    public function first(): string
    {
        if (!$this->parts['words'][0]) {
            echo isset($this->parts['words'][0]) ? 'falsy' : 'missing';
            echo count($this->parts['words']) === 0 ? 'missing' : 'falsy';

            return count($this->parts) === 0 ? 'missing' : 'falsy';
        }

        return 'truthy';
    }
}

/**
 * @param array<string, string> $row
 *
 * @return array{z: int, ...<string, string|int>}
 */
function spread(array $row): array
{
    if (!$row['x']) {
        $row = [...$row, 'z' => 1];
        echo isset($row['x']) ? 'falsy' : 'missing';

        return $row;
    }

    return ['z' => 2];
}

/** @param list<string> $parts */
function proven_by_a_passed_check(array $parts): string
{
    if ($parts[0]) {
        /** @mago-expect analysis:redundant-condition-given-docblock-type */
        return isset($parts[0]) ? 'truthy' : 'never';
    }

    return 'falsy';
}

/** @param non-empty-list<string> $parts */
function proven_by_the_list(array $parts): string
{
    if (!$parts[0]) {
        /** @mago-expect analysis:redundant-condition-given-docblock-type */
        return isset($parts[0]) ? 'falsy' : 'never';
    }

    return 'truthy';
}

/** @param array{x: string} $row */
function proven_by_the_shape(array $row): string
{
    if (!$row['x']) {
        /** @mago-expect analysis:redundant-condition-given-docblock-type */
        return isset($row['x']) ? 'falsy' : 'never';
    }

    return 'truthy';
}

/** @param list<string> $parts */
function proven_by_a_second_check(array $parts): string
{
    if (!$parts[0]) {
        if (!isset($parts[0])) {
            return 'missing';
        }

        /** @mago-expect analysis:redundant-condition-given-docblock-type */
        return isset($parts[0]) ? 'falsy' : 'never';
    }

    return 'truthy';
}

/** @param list<?string> $parts */
function keeps_a_proven_item_after_a_push(array $parts): int
{
    if ($parts[0] !== null && $parts[1] === null) {
        $parts[] = 'word';

        return strlen($parts[0]);
    }

    return 0;
}

/** @param array<string, mixed> $row */
function still_falsy_in_the_next_branch(array $row, bool $flag): string
{
    if ($row['x']) {
        return 'truthy';
        /** @mago-expect analysis:redundant-logical-operation,redundant-condition */
    } elseif ($flag && !$row['x']) {
        return 'flag';
    }

    return 'falsy';
}

/** @param list<string> $parts */
function proven_by_a_write(array $parts): string
{
    $row = ['x' => $parts[0]];
    $row['y'] = $parts[1];

    /** @mago-expect analysis:redundant-condition-given-docblock-type */
    return isset($row['x'], $row['y']) ? 'always' : 'never';
}
