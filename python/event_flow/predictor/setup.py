from setuptools import setup, find_packages

setup(
    name="trading_signal_predictor",
    version="0.1.0",
    packages=find_packages(where="src", exclude=["tests*"]),
    package_dir={"": "src"},
    install_requires=[],
    python_requires=">=3.10",
    entry_points={
        "console_scripts": [
            "trading-signal-predictor=trading_signal_predictor:main",
            "eval-trading-model=trading_signal_predictor.eval_model:main",
        ],
    },
)
