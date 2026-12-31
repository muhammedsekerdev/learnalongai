# Built from the repository's root, for the question packs:
# docker build -f server/Dockerfile .
FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /server
COPY server/Directory.Build.props ./
COPY server/src/ src/
RUN dotnet publish src/LearnAlongAI.Api -c Release -o /app

FROM mcr.microsoft.com/dotnet/aspnet:10.0
WORKDIR /app
COPY --from=build /app ./
COPY packs/ packs/
ENV Packs=packs
USER $APP_UID
EXPOSE 8080
ENTRYPOINT ["dotnet", "LearnAlongAI.Api.dll"]
