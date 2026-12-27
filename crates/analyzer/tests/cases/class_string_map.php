<?php

declare(strict_types=1);

namespace ClassStringMap;

interface Service
{
    public function run(): void;
}

final class Mailer implements Service
{
    #[\Override]
    public function run(): void {}

    public function mail(): void {}
}

final class Cache implements Service
{
    #[\Override]
    public function run(): void {}
}

final class Other {}

final class Container
{
    /** @var class-string-map<T of Service, T> */
    private array $services = [];

    /** @var class-string-map<T as Service, list<T>> */
    private array $tagged = [];

    /** @var class-string-map<T, T> */
    private array $anything = [];

    /**
     * @template U of Service
     * @param class-string<U> $class
     * @return U|null
     */
    public function find(string $class): ?Service
    {
        return $this->services[$class] ?? null;
    }

    /**
     * @template U of Service
     * @param class-string<U> $class
     * @return U
     */
    public function get(string $class): Service
    {
        if (isset($this->services[$class])) {
            return $this->services[$class];
        }

        exit('missing');
    }

    /**
     * @template U of Service
     * @param class-string<U> $class
     * @param U $service
     */
    public function set(string $class, Service $service): void
    {
        $this->services[$class] = $service;
        $this->tagged[$class][] = $service;
    }

    /**
     * @template U of Service
     * @param class-string<U> $class
     */
    public function setUnrelated(string $class, Service $service): void
    {
        $this->services[$class] = $service; // @mago-expect analysis:invalid-property-assignment-value
    }

    public function setKnown(): void
    {
        $this->services[Mailer::class] = new Mailer();
    }

    public function setWrong(): void
    {
        $this->services[Mailer::class] = new Cache(); // @mago-expect analysis:invalid-property-assignment-value
    }

    public function setOutside(): void
    {
        $this->services[Other::class] = new Other(); // @mago-expect analysis:invalid-property-assignment-value
    }

    public function mail(): void
    {
        $mailer = $this->services[Mailer::class] ?? null;
        \Mago\confirm($mailer, 'ClassStringMap\Mailer|null');
        $mailer?->mail();

        \Mago\confirm($this->tagged[Mailer::class] ?? [], 'list<ClassStringMap\Mailer>');
        \Mago\confirm($this->anything[Other::class] ?? null, 'ClassStringMap\Other|null');
    }

    public function runAll(): void
    {
        foreach ($this->services as $class => $service) {
            \Mago\confirm($class, 'class-string<ClassStringMap\Service>');
            \Mago\confirm($service, 'ClassStringMap\Service');
            $service->run();
        }

        \Mago\confirm(array_values($this->services), 'list<ClassStringMap\Service>');
        $this->plain($this->services);
        $this->map($this->services);
    }

    /**
     * @param class-string-map<T of Service, T> $map
     * @param array<class-string<Mailer>, Mailer> $mailers
     */
    public function merge(array $map, array $mailers): void
    {
        \Mago\confirm($map + $map, 'class-string-map<T of ClassStringMap\Service, T>');
        \Mago\confirm(
            array_merge($map, $mailers),
            'array<class-string<ClassStringMap\Mailer>|class-string<ClassStringMap\Service>, ClassStringMap\Service>',
        );
        \Mago\confirm(
            [...$map, ...$mailers],
            'array<class-string<ClassStringMap\Mailer>|class-string<ClassStringMap\Service>, ClassStringMap\Service>',
        );

        if (array_key_exists(Mailer::class, $map)) {
            \Mago\confirm($map[Mailer::class], 'ClassStringMap\Mailer');
        }

        if (!isset($map[Cache::class])) {
            $map[Cache::class] = new Cache();
        }

        \Mago\confirm(
            $map,
            "array{'ClassStringMap\Cache': ClassStringMap\Cache, ...<T of ClassStringMap\Service, T>}",
        );
        \Mago\confirm($map[Cache::class], 'ClassStringMap\Cache');
    }

    public function reset(): void
    {
        $this->services = [Mailer::class => new Mailer(), Cache::class => new Cache()];
        $this->services = [];
    }

    /**
     * @param array<class-string<Service>, Service> $services
     */
    public function plain(array $services): int
    {
        return count($services);
    }

    /**
     * @param class-string-map<X of Service, X> $services
     */
    public function map(array $services): int
    {
        return count($services);
    }
}

$container = new Container();
$container->get(Mailer::class)->mail();
$container->map([Mailer::class => new Mailer(), Cache::class => new Cache()]);
$container->map([Mailer::class => new Cache()]); // @mago-expect analysis:possibly-invalid-argument
$container->map(['nope' => new Cache()]); // @mago-expect analysis:possibly-invalid-argument
