<?php

declare(strict_types=1);

final class ClassStringBesideScalar
{
}

/**
 * @template T of object
 *
 * @param scalar|class-string<T> $type
 *
 * @return T|null
 */
function class_string_beside_scalar_make(mixed $type): ?object
{
    return null;
}

/**
 * @template T of object
 *
 * @param array-key|class-string<T> $type
 *
 * @return T|null
 */
function class_string_beside_array_key_make(int|string $type): ?object
{
    return null;
}

function class_string_template_beside_scalar_binds(): ?ClassStringBesideScalar
{
    $from_array_key = class_string_beside_array_key_make(ClassStringBesideScalar::class);
    if (null !== $from_array_key) {
        return $from_array_key;
    }

    return class_string_beside_scalar_make(ClassStringBesideScalar::class);
}
