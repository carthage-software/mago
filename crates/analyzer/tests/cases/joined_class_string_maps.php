<?php

declare(strict_types=1);

namespace JoinedClassStringMaps;

interface Service {}

class Log implements Service {}

final class Mailer implements Service {}

final class Cache implements Service {}

final class Container
{
    /** @var class-string-map<T of Service, T> */
    private array $services = [];

    /** @var class-string-map<L of Log, L> */
    private array $logs = [];

    /** @var array<K of 'a'|'b'|int, array{K}> */
    private array $renumbered = [];

    public function merge(self $other): void
    {
        $merged = array_merge($this->services, $other->services);
        \Mago\confirm($merged[Mailer::class] ?? null, 'JoinedClassStringMaps\Mailer|null');

        \Mago\confirm(array_merge($this->logs, $other->services), 'class-string-map<T of JoinedClassStringMaps\Service, T>');
        \Mago\confirm(array_replace($this->services, $other->logs), 'class-string-map<T of JoinedClassStringMaps\Service, T>');
        \Mago\confirm($this->services + $other->logs, 'class-string-map<T of JoinedClassStringMaps\Service, T>');
        \Mago\confirm([...$this->services, ...$other->logs], 'class-string-map<T of JoinedClassStringMaps\Service, T>');
        \Mago\confirm(array_merge($this->services, []), 'class-string-map<T of JoinedClassStringMaps\Service, T>');

        $this->services = $merged;
    }

    public function add(Mailer $mailer): void
    {
        \Mago\confirm(
            array_merge($this->services, [Mailer::class => $mailer]),
            "array{'JoinedClassStringMaps\Mailer': JoinedClassStringMaps\Mailer, ...<T of JoinedClassStringMaps\Service, T>}",
        );

        $this->services = array_merge($this->services, [Mailer::class => $mailer]);
        $this->services = array_merge([Mailer::class => $mailer], $this->services);
        $this->services = array_replace($this->services, [Mailer::class => $mailer]);
        $this->services = [...$this->services, Mailer::class => $mailer];
        $this->services = [Mailer::class => $mailer, ...$this->services];
        $this->services = $this->services + [Mailer::class => $mailer];
    }

    public function addWrong(Cache $cache): void
    {
        // @mago-expect analysis:invalid-property-assignment-value
        $this->services = array_merge($this->services, [Mailer::class => $cache]);
    }

    /**
     * @param array<class-string<Service>, Service> $services
     * @param class-string<Service> $class
     */
    public function unproven(array $services, string $class, Service $service): void
    {
        \Mago\confirm(
            array_merge($this->services, $services),
            'array<class-string<JoinedClassStringMaps\Service>, JoinedClassStringMaps\Service>',
        );
        \Mago\confirm(
            [...$this->services, $class => $service],
            'non-empty-array<class-string<JoinedClassStringMaps\Service>, JoinedClassStringMaps\Service>',
        );
    }

    /** @param array<class-string<Service>, Service> $services */
    public function either(self $other, bool $first, Mailer $mailer, Cache $cache, array $services): void
    {
        \Mago\confirm(
            $first ? $this->services : [Mailer::class => $mailer],
            'class-string-map<T of JoinedClassStringMaps\Service, T>',
        );
        \Mago\confirm($first ? $this->services : $other->logs, 'class-string-map<T of JoinedClassStringMaps\Service, T>');
        \Mago\confirm(
            $first ? $this->services : $services,
            'array<class-string<JoinedClassStringMaps\Service>, JoinedClassStringMaps\Service>',
        );

        $services = $this->services;
        if ($first) {
            $services = [Mailer::class => $mailer, Cache::class => $cache];
        } else {
            $services[Mailer::class] = $mailer;
        }

        \Mago\confirm($services[Mailer::class], 'JoinedClassStringMaps\Mailer');
        \Mago\confirm($services[Cache::class] ?? null, 'JoinedClassStringMaps\Cache|null');

        $this->services = $other->services ?: [Mailer::class => $mailer];
        $this->services = $first ? $other->services : [Mailer::class => $cache]; // @mago-expect analysis:invalid-property-assignment-value
    }

    public function renumber(self $other): void
    {
        \Mago\confirm(
            array_replace($this->renumbered, $other->renumbered),
            "array<K of int|string('a')|string('b'), array{0: K}>",
        );
        \Mago\confirm(
            array_merge($this->renumbered, $other->renumbered),
            "array<non-negative-int|string('a')|string('b'), array{0: int|string('a')|string('b')}>",
        );
    }
}
