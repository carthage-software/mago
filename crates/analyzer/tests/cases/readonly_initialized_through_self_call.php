<?php

declare(strict_types=1);

class ReadonlyInitializedThroughSelfCall
{
    private readonly string $value;

    public function __construct()
    {
        self::first();
    }

    private function first(): void
    {
        $this->second();
    }

    private function second(): void
    {
        $this->value = 'value';
    }

    public function get(): string
    {
        return $this->value;
    }
}

final class ReadonlyInitializedThroughProtectedCall
{
    private readonly string $value;

    public function __construct()
    {
        $this->initialize();
    }

    protected function initialize(): void
    {
        $this->value = 'value';
    }

    public function get(): string
    {
        return $this->value;
    }
}

class ReadonlyInitializerAlsoCalledThroughSelf
{
    private readonly string $value;

    public function __construct()
    {
        $this->initialize();
    }

    private function initialize(): void
    {
        // @mago-expect analysis:possibly-invalid-property-write
        $this->value = 'value';
    }

    public function reset(): void
    {
        self::initialize();
    }

    public function get(): string
    {
        return $this->value;
    }
}
