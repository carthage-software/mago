<?php

declare(strict_types=1);

interface InexactClassStringStorage
{
    /**
     * @template T of InexactClassStringStorage
     *
     * @param class-string<T> $class
     *
     * @psalm-assert-if-true T $this
     */
    public function instanceOfStorage(string $class): bool;
}

interface InexactClassStringSharedStorage extends InexactClassStringStorage
{
    public function share(): void;
}

/**
 * @template T of object
 *
 * @param class-string<T> $class
 *
 * @psalm-assert-if-true T $value
 */
function inexact_class_string_is_instance(object $value, string $class): bool
{
    return $value instanceof $class;
}

/**
 * @param class-string<InexactClassStringStorage> $type
 */
function assertion_template_from_inexact_class_string(InexactClassStringStorage $storage, string $type): string
{
    if ($storage->instanceOfStorage($type)) {
        return 'matched';
    }

    return inexact_class_string_is_instance($storage, $type) ? 'matched' : 'not';
}

function assertion_template_from_literal_class_string(InexactClassStringStorage $storage): void
{
    if ($storage->instanceOfStorage(InexactClassStringSharedStorage::class)) {
        $storage->share();
    }

    if (!inexact_class_string_is_instance($storage, InexactClassStringSharedStorage::class)) {
        return;
    }

    $storage->share();
}
