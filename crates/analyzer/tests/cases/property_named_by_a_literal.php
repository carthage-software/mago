<?php

declare(strict_types=1);

final class Plain
{
    public ?string $name = null;
}

function checked(Plain $plain): int
{
    if ($plain->{'name'} === null) {
        return 0;
    }

    return strlen($plain->{'name'}) + strlen($plain->name);
}

function written(): void
{
    $object = new stdClass();
    $object->{'0'} = 5;
    \Mago\confirm($object->{'0'}, 'int(5)');
}

function written_by_its_plain_name(Plain $plain): void
{
    if ($plain->{'name'} !== null) {
        $plain->name = null;
        \Mago\confirm($plain->{'name'}, 'null');
    }
}
