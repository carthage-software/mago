<?php

declare(strict_types=1);

final class ExistenceCheckedService
{
    public int $count = 0;

    public function boot(): void
    {
    }
}

/**
 * @param class-string<ExistenceCheckedService> $class
 *
 * @return class-string<ExistenceCheckedService>
 */
function method_check_keeps_the_class_string(string $class): string
{
    if (method_exists($class, 'boot')) {
        return $class;
    }

    return ExistenceCheckedService::class;
}

/**
 * @param class-string<ExistenceCheckedService> $class
 *
 * @return class-string<ExistenceCheckedService>
 */
function property_check_keeps_the_class_string(string $class): string
{
    if (property_exists($class, 'count')) {
        return $class;
    }

    return ExistenceCheckedService::class;
}
