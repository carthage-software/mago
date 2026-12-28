<?php

declare(strict_types=1);

final class CloneWithNamedArgument
{
    public int $value = 1;
}

function clone_with_named_argument(CloneWithNamedArgument $object): CloneWithNamedArgument
{
    return clone(object: $object);
}

function clone_with_named_argument_property(CloneWithNamedArgument $object): int
{
    return (clone(object: $object))->value;
}
