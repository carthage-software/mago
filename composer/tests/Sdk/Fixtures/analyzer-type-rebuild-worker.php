<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Fixtures;

use Closure;
use Mago\Sdk\Analyzer\FunctionReturnTypeProvider;
use Mago\Sdk\Analyzer\FunctionTarget;
use Mago\Sdk\Analyzer\Plugin;
use Mago\Sdk\Analyzer\PluginDefinition;
use Mago\Sdk\Analyzer\PluginRegistry;
use Mago\Sdk\Analyzer\ReturnTypeProviderContext;
use Mago\Sdk\Analyzer\Type;
use Mago\Sdk\Analyzer\Type\KeyedArrayType;
use Mago\Sdk\Extension;
use Mago\Sdk\Worker;

use function array_slice;
use function dirname;

require_once dirname(__DIR__, 4) . '/vendor/autoload.php';

final class TypeRebuildProvider implements FunctionReturnTypeProvider
{
    /** @param Closure(ReturnTypeProviderContext): ?Type $provide */
    public function __construct(
        private readonly string $function,
        private readonly Closure $provide,
    ) {}

    public function getTargets(): array
    {
        return [FunctionTarget::exact($this->function)];
    }

    public function getReturnType(ReturnTypeProviderContext $context): ?Type
    {
        $type = ($this->provide)($context);

        return $type === null ? null : Type::fromAtomics($type->atomicTypes[0], ...array_slice($type->atomicTypes, 1));
    }
}

/** @mago-expect lint:single-class-per-file */
final class TypeRebuildPlugin implements Plugin
{
    public function getDefinition(): PluginDefinition
    {
        return new PluginDefinition(
            'type-rebuild-test',
            'Type rebuild test',
            'Integration-test providers.',
            defaultEnabled: true,
        );
    }

    public function register(PluginRegistry $registry): void
    {
        $argument = static fn(ReturnTypeProviderContext $context): ?Type => $context->invocation->arguments[0]->type;

        $registry->registerFunctionReturnTypeProvider(new TypeRebuildProvider('rebuild', $argument));
        $registry->registerFunctionReturnTypeProvider(
            new TypeRebuildProvider('value_of', static function (ReturnTypeProviderContext $context) use (
                $argument,
            ): ?Type {
                $array = $argument($context)?->atomicTypes[0];

                return $array instanceof KeyedArrayType ? $array->valueType : null;
            }),
        );
        $registry->registerFunctionReturnTypeProvider(
            new TypeRebuildProvider('declared_by', static function (ReturnTypeProviderContext $context) use (
                $argument,
            ): ?Type {
                $function = $context->codebase->getFunction($argument($context)?->getLiteralString() ?? '');

                return $function?->parameters[0]->type?->type;
            }),
        );
    }
}

(new Worker(new Extension(
    identifier: 'mago/sdk-type-rebuild-test',
    name: 'Mago SDK type rebuild test',
    version: '1.0.0',
    analyzerPlugins: [new TypeRebuildPlugin()],
)))->run();
