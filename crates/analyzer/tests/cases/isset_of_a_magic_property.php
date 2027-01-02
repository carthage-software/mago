<?php

declare(strict_types=1);

/**
 * @property-read array{k: int} $data
 * @property-read int $num
 */
final class Record
{
    public function __get(string $name): mixed
    {
        return $name === 'num' ? 5 : ['k' => 1];
    }

    public function __isset(string $name): bool
    {
        return $name === 'other';
    }
}

function checks_a_magic_property(Record $record): void
{
    if (isset($record->num)) {
        echo 'num';
    }

    if (isset($record->data['k'])) {
        echo 'data';
    }

    echo $record->num ?? 'none';
}

function checks_after_a_read(Record $record): void
{
    echo $record->num;

    if (isset($record->num)) {
        echo 'num';
    }
}

function checks_for_an_empty_property(Record $record): string
{
    if (empty($record->data)) {
        return 'empty';
    }

    return 'full';
}

/** @param array{k?: int} $shape */
function only_key_of_a_shape(array $shape): void
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    if ($shape !== [] && isset($shape['k'])) {
        echo $shape['k'];
    }
}
