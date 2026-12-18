<?php

declare(strict_types=1);

/**
 * @template T
 */
final class MagicPropertyGenericBox
{
    /**
     * @param T $value
     */
    public function __construct(
        private readonly mixed $value,
    ) {}

    /**
     * @return T
     */
    public function __get(string $name): mixed
    {
        return $this->value;
    }
}

/**
 * @param MagicPropertyGenericBox<int> $box
 */
function magic_property_generic_type(MagicPropertyGenericBox $box): int
{
    return $box->name;
}

function magic_property_generic_type_without_arguments(MagicPropertyGenericBox $box): mixed
{
    return $box->name;
}
