<?php

declare(strict_types=1);

final class IssetGuardLazy
{
    private bool $isBlock;

    public function __construct()
    {
        $this->load();
        echo $this->isBlock ? 'block' : 'classic';
    }

    private function load(): bool
    {
        if (!isset($this->isBlock)) {
            $this->isBlock = is_dir(__DIR__);
        }

        return $this->isBlock;
    }
}

final class IssetGuardEmpty
{
    public string $value;

    /**
     * @param array<string, mixed> $options
     */
    public function __construct(array $options)
    {
        if (isset($options['value']) && is_string($options['value'])) {
            $this->value = $options['value'];
        }

        if (empty($this->value)) {
            $this->value = 'default';
        }
    }
}

final class IssetGuardElse
{
    private bool $value;

    public function __construct()
    {
        if (isset($this->value)) {
            echo 'set';
        } else {
            $this->value = true;
        }
    }
}

final class IssetGuardOnlyChecked
{
    // @mago-expect analysis:uninitialized-property
    private bool $value;

    public function __construct()
    {
        if (isset($this->value)) {
            echo 'set';
        }
    }
}
