<?php

declare(strict_types=1);

namespace NestedClassStringMap;

interface Service {}

interface Plugin {}

final class Mailer implements Service {}

final class Cache implements Service {}

final class Zip implements Plugin {}

class Log implements Service {}

final class FileLog extends Log {}

/**
 * @param class-string-map<T of Service, class-string-map<T of Plugin, T>> $map
 */
function same_name(array $map): void
{
    \Mago\confirm($map[Mailer::class] ?? [], 'class-string-map<T of NestedClassStringMap\Plugin, T>');
    \Mago\confirm($map[Mailer::class][Zip::class] ?? null, 'NestedClassStringMap\Zip|null');

    foreach ($map as $plugins) {
        \Mago\confirm($plugins[Zip::class] ?? null, 'NestedClassStringMap\Zip|null');
    }
}

/**
 * @param class-string-map<T of Service, class-string-map<T of T, T>> $map
 */
function bound_by_outer_name(array $map): void
{
    \Mago\confirm($map[Log::class] ?? [], 'class-string-map<T of NestedClassStringMap\Log, T>');
    \Mago\confirm($map[Log::class][FileLog::class] ?? null, 'NestedClassStringMap\FileLog|null');
}

/**
 * @param array<K of 'a'|'b', array<K of 'c'|'d', K>> $keys
 */
function nested_keys(array $keys): void
{
    \Mago\confirm($keys['a']['c'] ?? null, "null|string('c')");
}

/**
 * @template S of Service
 *
 * @param class-string-map<T of S, T> $map
 *
 * @return S
 */
function first(array $map): Service
{
    foreach ($map as $service) {
        return $service;
    }

    exit('empty');
}

/**
 * @template S
 *
 * @param class-string-map<T of Service, array{T, S}> $map
 *
 * @return S
 */
function second(array $map): mixed
{
    foreach ($map as [$_, $value]) {
        return $value;
    }

    exit('empty');
}

/** @template T of object */
final class Registry
{
    /** @var class-string-map<T of T, T> */
    public array $all = [];

    /** @param T $first */
    public function __construct(
        public object $first,
    ) {}
}

/** @param Registry<Service> $registry */
function fill(Registry $registry): void
{
    \Mago\confirm($registry->all, 'class-string-map<T of NestedClassStringMap\Service, T>');
    \Mago\confirm($registry->all[Mailer::class] ?? null, 'NestedClassStringMap\Mailer|null');

    $registry->all[Mailer::class] = new Mailer();
    $registry->all[Mailer::class] = new Cache(); // @mago-expect analysis:invalid-property-assignment-value
}

same_name([Mailer::class => [Zip::class => new Zip()]]);
same_name([Mailer::class => [Zip::class => new Mailer()]]); // @mago-expect analysis:possibly-invalid-argument

\Mago\confirm(first([Mailer::class => new Mailer()]), 'NestedClassStringMap\Mailer');
\Mago\confirm(second([Mailer::class => [new Mailer(), 5]]), 'int(5)');
