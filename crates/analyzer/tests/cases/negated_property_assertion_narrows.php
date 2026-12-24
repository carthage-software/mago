<?php

declare(strict_types=1);

final class NegatedAssertionService
{
    public function run(): void
    {
    }
}

final class NegatedAssertionHolder
{
    public function __construct(
        private ?NegatedAssertionService $service,
    ) {}

    /**
     * @psalm-assert-if-true null $this->service
     */
    public function hasNoService(): bool
    {
        return $this->service === null;
    }

    /**
     * @psalm-assert-if-true !null $this->service
     */
    public function hasService(): bool
    {
        return $this->service !== null;
    }

    public function runWhenPresent(): void
    {
        if ($this->hasNoService()) {
            return;
        }

        $this->service->run();
    }

    public function serviceWhenMissing(): null
    {
        if (!$this->hasService()) {
            return $this->service;
        }

        return null;
    }
}
