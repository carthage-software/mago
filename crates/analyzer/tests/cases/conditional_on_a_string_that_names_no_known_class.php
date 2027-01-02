<?php

declare(strict_types=1);

final class KnownService {}

/**
 * @template T of object
 *
 * @param class-string<T>|string $id
 *
 * @return ($id is class-string<T> ? T : string)
 */
function get_service(string $id): object|string
{
    return $id;
}

/**
 * @return ($id is class-string ? int : string)
 */
function describe_service(string $id): int|string
{
    return class_exists($id) ? 1 : $id;
}

function known_service_by_class(): KnownService
{
    return get_service(KnownService::class);
}

function known_service_by_name(): int
{
    return describe_service('KnownService');
}

function service_that_may_be_a_class(): object|string
{
    return get_service('logger');
}

function description_of_a_name_that_may_be_a_class(): int|string
{
    return describe_service('logger');
}

function description_of_a_name_that_is_no_class(): string
{
    return describe_service('not a class');
}

function service_is_not_surely_a_class(): object
{
    return get_service('logger'); // @mago-expect analysis:invalid-return-statement
}
