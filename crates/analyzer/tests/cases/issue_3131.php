<?php

declare(strict_types=1);

abstract class Issue3131Base
{
    protected const string LABEL = 'label';

    protected string $name = 'name';

    protected static string $shared = 'shared';

    private string $secret = 'secret';

    protected function randomMachineName(): string
    {
        return 'random' . $this->secret;
    }

    protected static function build(): string
    {
        return 'built';
    }
}

trait Issue3131Creation
{
    public function create(): string
    {
        assert($this instanceof Issue3131Base);

        return $this->randomMachineName();
    }

    public function others(): string
    {
        assert($this instanceof Issue3131Base);
        $this->name = 'renamed';

        return $this::build() . $this::LABEL . $this::$shared . $this->name;
    }

    public function withoutNarrowing(Issue3131Base $base): string
    {
        // @mago-expect analysis:invalid-method-access
        return $base->randomMachineName();
    }
}

final class Issue3131Test extends Issue3131Base
{
    use Issue3131Creation;
}
