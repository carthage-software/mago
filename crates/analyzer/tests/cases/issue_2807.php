<?php

declare(strict_types=1);

/**
 * @psalm-type Spec = array{name?: string, required?: bool}
 * @psalm-type FilterSpec = array{type?: string}&array<array-key, Spec>
 */
final class Issue2807Repro
{
    /** @return FilterSpec */
    public function literal(): array
    {
        return ['a' => ['required' => true], 'b' => ['required' => false]];
    }

    /**
     * @param list<string> $names
     *
     * @return FilterSpec
     */
    public function loopStringKeys(array $names): array
    {
        $spec = [];
        foreach ($names as $name) {
            $spec[$name] = ['required' => true];
        }

        return $spec;
    }

    /**
     * @param list<string> $names
     *
     * @return FilterSpec
     */
    public function loopList(array $names): array
    {
        $spec = [];
        foreach ($names as $name) {
            $spec[] = ['name' => $name, 'required' => true];
        }

        return $spec;
    }

    /**
     * @param list<Spec> $specs
     *
     * @return FilterSpec
     */
    public function passList(array $specs): array
    {
        return $specs;
    }

    /**
     * @param array<int, array{required: bool}> $specs
     *
     * @return FilterSpec
     */
    public function passIntKeyed(array $specs): array
    {
        return $specs;
    }
}

