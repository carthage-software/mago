<?php

declare(strict_types=1);

namespace ArrayKeyTemplate;

/**
 * @phpstan-type Config array{port: int, host: string}
 */
final class Settings
{
    /** @var array<K of key-of<Config>, Config[K]> */
    private array $values = [];

    /**
     * @param array<K of key-of<Config>, Config[K]> $values
     */
    public function merge(array $values): void
    {
        \Mago\confirm($values['port'] ?? null, 'int|null');
        \Mago\confirm($values['host'] ?? null, 'null|string');

        foreach ($values as $key => $value) {
            \Mago\confirm($key, "string('host')|string('port')");
            \Mago\confirm($value, 'int|string');
        }

        $this->values = $values;
    }

    public function setPort(): void
    {
        $this->values['port'] = 80;
    }

    public function setWrongPort(): void
    {
        $this->values['port'] = 'http'; // @mago-expect analysis:invalid-property-assignment-value
    }
}

$settings = new Settings();
$settings->merge(['port' => 80, 'host' => 'localhost']);
$settings->merge(['port' => 'http']); // @mago-expect analysis:possibly-invalid-argument
$settings->merge(['user' => 'root']); // @mago-expect analysis:possibly-invalid-argument
