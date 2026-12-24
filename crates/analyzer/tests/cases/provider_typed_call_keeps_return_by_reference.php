<?php

namespace Psr\Container {
    interface ContainerInterface
    {
        public function get(string $id): mixed;
    }
}

namespace App {
    use Psr\Container\ContainerInterface;

    final class Service
    {
    }

    final class MyContainer implements ContainerInterface
    {
        /** @var array<string, mixed> */
        private array $services = [];

        public function &get(string $id): mixed
        {
            return $this->services[$id];
        }
    }

    function set_value(mixed &$value): void
    {
        $value = 1;
    }

    function run(MyContainer $container): void
    {
        set_value($container->get(Service::class));
        set_value($container->get('other'));
    }
}
